//! What pmtui knows and says about the `pmd` process: the liveness probe over the
//! singleton flock, the outcome type an ensure returns, the timings both use, and the
//! predicate for whether pmd's sweep drives a mode at all. Pure observation and
//! vocabulary — the spawning/stopping is `App`'s, in `app/pmd.rs`.

use crate::*;

/// Idle drains an Autopilot claude arm waits for pmd to pin a conversation id (see
/// [`App::armed_drains_left`]). The idle tick is ~500ms, so 60 ≈ 30 SECONDS — ~60x one pmd sweep.
pub(crate) const AUTOPILOT_ARM_DRAINS: u32 = 60;

/// How long a daemon-liveness observation is reused before re-probing (see
/// [`App::daemon_live`]).
///
/// The run loop re-renders every ~500ms tick, so an uncached probe would `open()` + `flock()` twice
/// a second forever. At 3s one probe covers ~6 frames and a dead daemon is reported within ~3s.
pub(crate) const DAEMON_PROBE_TTL: Duration = Duration::from_secs(3);

/// Consecutive FRESH `Down` observations (so `>= N * DAEMON_PROBE_TTL` ≈ 9s of
/// continuous DOWN) required before an armed Autopilot auto-open gives up on the
/// daemon it just ensured. See [`armed_wait_decision`] for why one sample is not enough.
pub(crate) const DAEMON_DOWN_DISARM_SAMPLES: u32 = 4;

/// What pmtui last OBSERVED about the daemon singleton flock. Three values, not a bool: "the probe
/// failed" must never be reported as either an outage or a running daemon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DaemonLive {
    /// Somebody holds the singleton flock ⇒ a `pmd` is running for this
    /// `(registry, socket)`.
    Up,
    /// The lock is free, or was never created ⇒ nothing is driving anything.
    Down,
    /// The probe itself failed. NEVER claim up.
    Unknown,
}

impl DaemonLive {
    /// The status-bar chip: text + a BASIC ANSI colour (so the user's terminal theme
    /// still wins). `DOWN` is shouted because it is the actionable one.
    pub(crate) fn chip(self) -> (&'static str, Color) {
        match self {
            DaemonLive::Up => ("pmd up", agent_manager::theme::live()),
            DaemonLive::Down => ("pmd DOWN", agent_manager::theme::hard()),
            DaemonLive::Unknown => ("pmd ?", agent_manager::theme::soft()),
        }
    }
}

/// Probe the daemon singleton flock ONCE, non-creating. The `(registry, socket)` →
/// path mapping is `lease::daemon_lock_path`, the same one `pmd` itself derives, and
/// `lease::is_held` is the NON-CREATING probe: `ensure_daemon`'s `lease::try_acquire`
/// would create the file, and several pmtui tests read its existence as proof that an
/// ensure ran.
pub(crate) fn probe_daemon_live(registry: &Path, socket: &str) -> DaemonLive {
    match lease::is_held(&lease::daemon_lock_path(registry, socket)) {
        Ok(Some(true)) => DaemonLive::Up,
        // Free and never-created are the same fact for the human: nothing is driving.
        Ok(Some(false)) | Ok(None) => DaemonLive::Down,
        Err(_) => DaemonLive::Unknown,
    }
}

/// The outcome of [`App::ensure_daemon`]. Typed rather than a bare `String` because
/// one caller has to BRANCH on it instead of merely printing it: the Autopilot
/// first-Enter arm (see [`autopilot_first_enter`]) is only honest if a daemon really is
/// up to make it come true, and "pmd binary not found" must NOT be armed behind an
/// encouraging status.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DaemonEnsure {
    /// The singleton flock was free and we spawned a `pmd`.
    Started,
    /// A `pmd` already holds the singleton flock.
    AlreadyRunning,
    /// No daemon is up and we could not start one (missing binary, spawn or flock
    /// error). Carries the human-readable reason.
    Failed(String),
}

impl DaemonEnsure {
    /// Whether a `pmd` is up as a result of this ensure — the PRECONDITION the
    /// Autopilot arm needs before it may promise the human a drive.
    ///
    /// `Started` is the honest best we can know: `spawn` succeeded, but a daemon can still die
    /// during boot. That residual is what the BOUNDED arm ([`App::armed_drains_left`]) catches.
    pub(crate) fn is_up(&self) -> bool {
        matches!(self, Self::Started | Self::AlreadyRunning)
    }
}

impl std::fmt::Display for DaemonEnsure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Started => f.write_str("daemon started"),
            Self::AlreadyRunning => f.write_str("daemon already running"),
            Self::Failed(reason) => f.write_str(reason),
        }
    }
}

/// Whether `pmd`'s sweep actually DRIVES this mode — i.e. whether a running daemon
/// is what "autopilot on" needs for such a row. Every row is a `Mode::AgentLoop`
/// session that pmd drives (under Autopilot), so this holds for the one mode.
pub(crate) fn pmd_drives(mode: Mode) -> bool {
    matches!(mode, Mode::AgentLoop)
}

/// How long [`App::stop_daemon`] waits for a signalled daemon to release the singleton
/// lock: 20 x 50ms = 1s. Generous against pmd's own sweep, and bounded because a
/// dashboard must never hang on a process that refuses to die.
pub(crate) const DAEMON_STOP_TRIES: u32 = 20;
pub(crate) const DAEMON_STOP_WAIT: Duration = Duration::from_millis(50);

/// Start `pmd` for `(registry, socket)` unless one holds its lock: the check every start goes
/// through, the dashboard's `ensure_daemon` and `pmtui session --start-pmd` alike. `owner` is the
/// socket-owner lock, so a socket another registry's pmd drives is refused, not shared.
pub(crate) fn ensure_pmd_with(
    registry: &Path,
    socket: &str,
    owner: &Path,
    spawn: impl FnOnce() -> DaemonEnsure,
) -> DaemonEnsure {
    let lock = lease::daemon_lock_path(registry, socket);
    if let Some(parent) = lock.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match lease::try_acquire(&lock) {
        // Was free => no daemon is running => drop the probe lease so pmd can take it, then spawn.
        Ok(Some(l)) => {
            drop(l);
            match lease::try_acquire(owner) {
                Ok(Some(owner_probe)) => {
                    drop(owner_probe);
                    spawn()
                }
                Ok(None) => {
                    DaemonEnsure::Failed(format!("socket {socket} belongs to another registry"))
                }
                Err(e) => DaemonEnsure::Failed(format!("socket ownership check failed: {e}")),
            }
        }
        Ok(None) => DaemonEnsure::AlreadyRunning,
        Err(e) => DaemonEnsure::Failed(format!("daemon check failed: {e}")),
    }
}

/// The detached `pmd` command for `(registry, socket)`: its own process group, null stdin, and
/// stdout/stderr to `<registry-dir>/pmd.log`, so it outlives the process that started it — a
/// dashboard, or an ssh command that returns as soon as it has spoken.
pub(crate) fn pmd_command(
    pmd: &Path,
    registry: &Path,
    socket: &str,
) -> Result<std::process::Command, String> {
    use std::os::unix::process::CommandExt;

    if !pmd.exists() {
        return Err(format!("pmd binary not found at {}", pmd.display()));
    }
    let log_path = registry.parent().unwrap_or(Path::new(".")).join("pmd.log");
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path);
    let mut cmd = std::process::Command::new(pmd);
    cmd.arg("--socket")
        .arg(socket)
        .arg("--registry")
        .arg(registry)
        .stdin(std::process::Stdio::null())
        .process_group(0);
    match log {
        Ok(f) => {
            let f2 = f.try_clone().ok();
            cmd.stdout(std::process::Stdio::from(f));
            // stderr must NEVER fall back to inherit: an inherited fd would let pmd's `eprintln!`
            // corrupt a live dashboard, or hold an ssh channel open. If the clone failed, send
            // stderr to /dev/null instead.
            match f2 {
                Some(f2) => cmd.stderr(std::process::Stdio::from(f2)),
                None => cmd.stderr(std::process::Stdio::null()),
            };
        }
        Err(_) => {
            cmd.stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
        }
    }
    Ok(cmd)
}

/// `pmtui session --start-pmd`: start this host's pmd, the sibling of the running pmtui, unless
/// one runs. The spawned child is not waited on: this process exits right after, and pmd is
/// reparented to init.
pub(crate) fn start_pmd_here(registry: &Path, socket: &str) -> DaemonEnsure {
    start_pmd_beside(
        registry,
        socket,
        &lease::socket_owner_lock_path(socket),
        std::env::current_exe(),
    )
}

/// [`start_pmd_here`] with the owner lock and the running executable given, so a test can point
/// it at a stub `pmd`.
pub(crate) fn start_pmd_beside(
    registry: &Path,
    socket: &str,
    owner: &Path,
    exe: std::io::Result<PathBuf>,
) -> DaemonEnsure {
    ensure_pmd_with(registry, socket, owner, || {
        let Some(pmd) = exe.ok().and_then(|exe| App::pmd_path_for_executable(&exe)) else {
            return DaemonEnsure::Failed("could not locate pmd".into());
        };
        match pmd_command(&pmd, registry, socket).map(|mut cmd| cmd.spawn()) {
            Ok(Ok(_child)) => DaemonEnsure::Started,
            Ok(Err(e)) => DaemonEnsure::Failed(format!("daemon start failed: {e}")),
            Err(e) => DaemonEnsure::Failed(e),
        }
    })
}
