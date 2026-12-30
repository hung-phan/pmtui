//! Starts `pmtui broker --drain` while the fleet's scheduled work is still OUTSTANDING.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A schedule names a minute, so a stranded request is at most that much later.
pub(crate) const DRAIN_BACKOFF: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct Drains {
    last_attempt: Option<Instant>,
    // shortcut: a self-exec forgets these, so a drain alive across it stays defunct until pmd exits.
    pub(crate) children: Vec<Child>,
}

impl Drains {
    /// Collect the drains that have exited. Never blocks: a drain still running is left alone.
    ///
    /// Written as a loop rather than `retain_mut(|child| …)` because a closure handed to a std
    /// generic is reported as EXECUTED ZERO TIMES while the lines inside it read as covered, and
    /// on a file this small each phantom function costs the 95% gate 17%.
    pub(crate) fn reap(&mut self) {
        let mut alive = Vec::with_capacity(self.children.len());
        for mut child in self.children.drain(..) {
            if !matches!(child.try_wait(), Ok(Some(_))) {
                alive.push(child);
            }
        }
        self.children = alive;
    }

    /// Whether the backoff window from the last attempt is still open.
    fn waiting(&self, now: Instant) -> bool {
        match self.last_attempt {
            Some(last) => now.duration_since(last) < DRAIN_BACKOFF,
            None => false,
        }
    }

    /// RECONCILED FROM DURABLE STATE, not from what this pmd just published: a drain that loses the
    /// lease to an exiting broker, or a crash between publish and launch, would otherwise strand
    /// the request for ever.
    ///
    /// The question is `spawn::debt::outstanding_in`, which `pmtui broker --drain` stops on — one
    /// definition of "finished" for the process that starts a broker and the one that is a broker.
    /// It is NOT "the directory holds a request": a request file outlives its answer by
    /// `spawn::RETENTION_SECS`, seven days, so a daily task would leave this starting a drain every
    /// backoff window for a week after each run. The subagent that built this launcher found that
    /// from the retention constant while the brief said "any request file".
    /// → `docs/decisions.md`, "pmd starts a drain broker from the request directory".
    pub(crate) fn reconcile(
        &mut self,
        registry: &Path,
        socket: &str,
        now: Instant,
        // `dyn`, NOT `impl`: each caller of a generic here mints its own copy of the whole
        // function, and the production instantiation then shows as uncovered however thoroughly
        // the tests exercise their own. One instantiation is also simply less code.
        pmtui: &dyn Fn() -> Option<PathBuf>,
        launch: &mut dyn FnMut(&mut Command) -> std::io::Result<Child>,
    ) {
        self.reap();
        if self.waiting(now) {
            return;
        }
        // THE SCHEDULER'S DIRECTORY ALONE. A child a session asked for still waits for a dashboard,
        // which is what `spawn_without_a_dashboard_is_queued_then_created_when_one_starts` pins;
        // widening this to every row would change that without being asked to.
        let reg = match agent_manager::registry::Registry::load(registry) {
            Ok(reg) => reg,
            // An unreadable list is not "no work". Try again next window rather than conclude.
            Err(error) => {
                eprintln!("pmd: drain reconcile could not read the session list: {error}");
                return;
            }
        };
        let dirs = [agent_manager::spawn::debt::scheduler_request_dir(registry)];
        let Some(why) = agent_manager::spawn::debt::outstanding_in(&reg, &dirs) else {
            return;
        };
        self.last_attempt = Some(now);
        let Some(pmtui) = pmtui() else {
            eprintln!("pmd: scheduled work waits ({why}), but no runnable pmtui is beside pmd");
            return;
        };
        match launch(&mut drain_command(&pmtui, registry, socket)) {
            Ok(child) => self.children.push(child),
            Err(error) => eprintln!("pmd: drain broker start failed: {error}"),
        }
    }
}

/// Detached like `pmtui`'s own `pmd_command`: its own process group, null stdin, and output to
/// `pmd.log`, never inherited.
fn drain_command(pmtui: &Path, registry: &Path, socket: &str) -> Command {
    use std::os::unix::process::CommandExt as _;

    let mut command = Command::new(pmtui);
    command
        .args(["broker", "--drain", "--registry"])
        .arg(registry)
        .args(["--socket", socket])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(registry.with_file_name("pmd.log"));
    if let Ok(log) = log {
        if let Ok(errors) = log.try_clone() {
            command.stderr(errors);
        }
        command.stdout(log);
    }
    command
}
