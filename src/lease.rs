//! Cross-process, per-project driver lease (design §5/§11: "one driver per
//! project"). A `pmd` takes a project's lease before driving it; a second daemon
//! — or a stray manual run — cannot double-drive because `flock(LOCK_EX)` is
//! exclusive across processes.
//!
//! The lock is held by an open file descriptor, so the kernel releases it
//! automatically when the holder exits or crashes. Unlike a PID/TTL lock file,
//! there is nothing stale to reconcile: a crashed daemon's lease is immediately
//! re-acquirable by the next one.

use std::fs::OpenOptions;
use std::io;
use std::path::Path;

use rustix::fs::{FlockOperation, flock};

/// A held exclusive lock on a project. Dropping it (or the process exiting)
/// releases the lock. The file handle is the lock, so it is kept alive here.
#[derive(Debug)]
pub struct ProjectLease {
    _file: std::fs::File,
}

/// The daemon-singleton flock path for a `(registry, socket)`:
/// `<registry-dir>/pmd-<socket>-<registry-hash>.lock`. Both `pmd` (which holds it
/// for its whole life) and `pmtui` (which probes it non-blocking) MUST derive it
/// identically, or the liveness check desyncs. Falls back to the current dir when
/// the registry path has no parent (e.g. a bare `registry.json`).
pub fn daemon_lock_path(registry: &Path, socket: &str) -> std::path::PathBuf {
    registry_socket_lock_path(registry, "pmd", socket)
}

/// Stop request consumed by the pmd that owns [`daemon_lock_path`].
pub fn daemon_stop_path(registry: &Path, socket: &str) -> std::path::PathBuf {
    registry_socket_lock_path(registry, "pmd-stop", socket)
}

/// Socket-global owner lock. A second registry cannot run another pmd against
/// the same tmux server and reap or type into the first registry's sessions.
pub fn socket_owner_lock_path(socket: &str) -> std::path::PathBuf {
    socket_lock_path(&runtime_lock_root(), "pmd-owner", socket)
}

fn socket_lock_path(root: &Path, kind: &str, socket: &str) -> std::path::PathBuf {
    lock_path(root, kind, socket, socket.as_bytes())
}

fn registry_socket_lock_path(registry: &Path, kind: &str, socket: &str) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;

    // THE LITERAL SPELLING, UNLIKE EVERY SIBLING PATH, AND THE DIFFERENCE IS THE UPGRADE.
    //
    // A sibling path lands in the registry's own directory, so resolving it is free: under a
    // symlinked DIRECTORY both spellings already name one inode, and a running old build and a new
    // one still exclude each other. A hash of the path string has no such property — resolving it
    // RENAMES the lock, so a new build cannot see the singleton an old one holds.
    //
    // Measured by the Mac session against a pre-resolution pmd: the old client said `pmd_ready
    // true` and the resolved client said "no pmd runs here", then "socket belongs to another
    // registry" with `--start-pmd`. It heals when the binary is replaced in place, because pmd
    // restarts itself on the new build, and NOT when the running one came from another path.
    //
    // What that leaves open: a registry reached through a FILE alias still gets a singleton per
    // spelling. Narrow, now that a save writes through an alias instead of over it, and a visible
    // failure (two dashboards) rather than a silent one.
    // → `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
    let mut scope = registry.as_os_str().as_bytes().to_vec();
    scope.push(0);
    scope.extend_from_slice(socket.as_bytes());
    lock_path(&registry_lock_root(registry), kind, socket, &scope)
}

fn lock_path(root: &Path, kind: &str, socket: &str, scope: &[u8]) -> std::path::PathBuf {
    let safe: String = socket
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let safe = if safe.is_empty() {
        "socket"
    } else {
        safe.as_str()
    };
    root.join(format!("{kind}-{safe}-{:016x}.lock", fnv64(scope)))
}

pub(crate) fn fnv64(value: &[u8]) -> u64 {
    value.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn registry_lock_root(registry: &Path) -> std::path::PathBuf {
    registry
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

fn runtime_lock_root() -> std::path::PathBuf {
    let xdg_runtime_dir = std::env::var_os("XDG_RUNTIME_DIR");
    let home = std::env::var_os("HOME");
    runtime_lock_root_from(
        xdg_runtime_dir.as_deref(),
        home.as_deref(),
        &std::env::temp_dir(),
    )
}

fn runtime_lock_root_from(
    xdg_runtime_dir: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
    temp_dir: &Path,
) -> std::path::PathBuf {
    if let Some(dir) = xdg_runtime_dir.filter(|s| !s.is_empty()) {
        return std::path::PathBuf::from(dir).join("agent-manager");
    }
    if let Some(home) = home.filter(|s| !s.is_empty()) {
        return std::path::PathBuf::from(home).join(".cache/agent-manager/locks");
    }
    temp_dir.join("agent-manager-locks")
}

/// `<registry-dir>/pmtui-<socket>.lock` — the DASHBOARD's single-instance lock, held for pmtui's
/// whole life so a second dashboard on the same `(registry, socket)` refuses to start.
///
/// A SEPARATE file from [`daemon_lock_path`] on purpose: pmtui and the `pmd` it spawns share a
/// socket and must both run, so they cannot share one lock.
pub fn pmtui_lock_path(registry: &Path, socket: &str) -> std::path::PathBuf {
    registry_socket_lock_path(registry, "pmtui", socket)
}

/// Cooperative handoff request consumed only by the pmtui instance whose owner nonce it names.
pub fn pmtui_takeover_path(registry: &Path, socket: &str) -> std::path::PathBuf {
    registry_socket_lock_path(registry, "pmtui-takeover", socket)
}

/// The registry's REAL spelling, which every path derived from a registry goes through.
///
/// A DERIVED PATH IS ONLY AS UNIQUE AS THE SPELLING IT CAME FROM. `Registry::load` follows a file
/// symlink, so one registry can be named by two paths; a lock, a waiters file or a request root is
/// that path plus a suffix or a hash of it. Two processes naming one registry through different
/// paths would therefore take DIFFERENT broker leases and both broker, and write their spawn
/// requests into different directories. Resolving here, at the one choke point each family already
/// funnels through, makes every derived path agree without any caller being told.
///
/// THE FILE IS OFTEN ABSENT — a first run creates it — so its parent is resolved instead and the
/// name re-joined, which still collapses a symlinked directory. A path nothing can resolve is
/// returned unchanged: a caller opening it will report the real error, and inventing a different
/// path here would only move the failure somewhere harder to read.
///
/// → `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
pub fn canonical_registry(registry: &Path) -> std::path::PathBuf {
    if let Ok(real) = std::fs::canonicalize(registry) {
        return real;
    }
    match (registry.parent(), registry.file_name()) {
        // A BARE NAME'S PARENT IS THE EMPTY PATH, AND THAT IS THE CURRENT DIRECTORY. Left as
        // "unresolvable", `--registry registry.json` kept its spelling while the file was absent
        // and became absolute on the first write, so the hashed names differed before and after
        // it. `canonicalize("")` is an error, so the empty parent is spelled `.` here.
        (Some(dir), Some(name)) => std::fs::canonicalize(if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        })
        .map(|dir| dir.join(name))
        .unwrap_or_else(|_| registry.to_path_buf()),
        _ => registry.to_path_buf(),
    }
}

/// `<registry>.<suffix>`, beside the registry under its real spelling.
fn registry_sibling(registry: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = canonical_registry(registry).into_os_string();
    name.push(suffix);
    std::path::PathBuf::from(name)
}

/// `<registry>.spawn-broker.lock`: the spawn broker's lease, keyed by the registry alone. The
/// dashboard singleton ([`pmtui_lock_path`]) is per `(registry, socket)`, so two dashboards on one
/// registry under different sockets both hold one; only the holder of this lease turns spawn
/// requests into rows, so no request can become two children. It sits beside the registry file,
/// under [`canonical_registry`], so every spelling of the registry's path names the same lock.
pub fn spawn_broker_lock_path(registry: &Path) -> std::path::PathBuf {
    registry_sibling(registry, ".spawn-broker.lock")
}

/// `<registry>.spawn-broker.waiters`: the file every process WAITING for
/// [`spawn_broker_lock_path`] holds a SHARED lock on, for exactly as long as it waits.
///
/// THE LOCK IS THE REQUEST. Its predecessor was a JSON marker naming the asker's pid and the time,
/// and that shape could not answer the only question a holder has — "is anybody still waiting?" —
/// for two measured reasons. One marker per registry meant two waiters overwrote each other's and
/// whichever gave up first cleared it for both. And a waiter killed with `SIGKILL` left its marker
/// behind, so a later unrelated drain handed over to nobody. A `/proc` liveness check on the pid was
/// tried in between and REGRESSED, because the asker had already exited and because a host without
/// `/proc` could then never hand over at all.
///
/// A shared lock answers both: overlapping waiters each hold one, and the kernel releases a dead
/// holder's. `pmtui-codex` measured the primitive on Linux — a `LOCK_EX|LOCK_NB` probe acquired with
/// no waiters, blocked with two, STAYED blocked after the first exited normally, and acquired once
/// the second was `SIGKILL`ed and reaped.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
///
/// KEYED BY THE REGISTRY ALONE, like the lock it is about, and deliberately NOT like
/// [`pmtui_takeover_path`], which is per `(registry, socket)` because it hands over the DASHBOARD
/// singleton. Two dashboards on one registry under different sockets each hold their own
/// singleton, and only one of them can be the broker, so a socket-keyed request would name the
/// wrong thing. → `docs/decisions.md`, "a drain yields the broker lease to a dashboard that wants
/// it".
pub fn broker_waiters_path(registry: &Path) -> std::path::PathBuf {
    registry_sibling(registry, ".spawn-broker.waiters")
}

/// Join the waiters at `lock_path` by taking a SHARED lock, held until the guard drops.
///
/// Shared rather than exclusive so waiters do not exclude each other: the holder asks only whether
/// ANY of them is there. `Ok(None)` means the probe on the other side held its exclusive test lock
/// for the microseconds this attempt landed in — see [`is_held`], which documents that window.
///
/// A CALLER MUST RETRY `Ok(None)` ITSELF. This said "the caller is already retrying" and that was
/// not true of the first one: it gave up and reported a wait it had never run. `pmtui-codex`
/// measured 5,254 of 100,000 real calls answering `None` under continuous probing from another
/// process, so this is reachable rather than theoretical.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
pub fn join_waiters(lock_path: &Path) -> io::Result<Option<ProjectLease>> {
    if let Some(parent) = lock_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)?;
    lock_outcome(flock(&file, FlockOperation::NonBlockingLockShared))
        .map(|taken| taken.then_some(ProjectLease { _file: file }))
}

/// `<file>.write.lock`: held only across ONE read-modify-write of that file — the registry
/// ([`crate::registry::Registry::update`]) and a session's answers inbox
/// ([`crate::state::append_answer`]), both of which have two writer PROCESSES since a dashboard
/// can delegate a verb to another host's own `pmtui session`.
///
/// Keyed by the FILE's path ALONE, because the file is what is protected — two dashboards on one
/// registry under different sockets must contend for it, which is exactly the case the
/// per-`(registry, socket)` singleton misses. It sits beside the file, so every spelling of that
/// path names one lock.
pub fn write_lock_path(file: &Path) -> std::path::PathBuf {
    let mut name = file.as_os_str().to_os_string();
    name.push(".write.lock");
    std::path::PathBuf::from(name)
}

/// Try to take the project's driver lock without blocking:
/// - `Ok(Some(lease))` — acquired; this process now owns the project.
/// - `Ok(None)` — another live process holds it; the caller must not drive.
/// - `Err(_)` — an I/O fault creating/opening the lock file.
pub fn try_acquire(lock_path: &Path) -> io::Result<Option<ProjectLease>> {
    if let Some(parent) = lock_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)?;
    lock_outcome(flock(&file, FlockOperation::NonBlockingLockExclusive))
        .map(|taken| taken.then_some(ProjectLease { _file: file }))
}

/// Classify one non-blocking `flock` attempt the same way for every caller: `Ok(true)` when this
/// process took the lock, `Ok(false)` when another process holds it (EWOULDBLOCK == EAGAIN on
/// Linux), and any other errno as an I/O error rather than a free lock.
pub(crate) fn lock_outcome(result: rustix::io::Result<()>) -> io::Result<bool> {
    match result {
        Ok(()) => Ok(true),
        Err(e) if e == rustix::io::Errno::WOULDBLOCK || e == rustix::io::Errno::AGAIN => Ok(false),
        Err(e) => Err(io::Error::from_raw_os_error(e.raw_os_error())),
    }
}

/// [`try_acquire`], retried a few times before concluding somebody else owns the lock.
///
/// A CONTENDED ATTEMPT IS NOT PROOF OF A LIVE OWNER. `flock` has no peek, so every liveness probe
/// here tests a lock by TAKING it and releasing it microseconds later ([`is_held`], which pmtui's
/// status bar runs every few seconds; `pmtui::ensure_daemon`, which acquires, drops, then spawns).
/// A single-shot attempt landing in one of those windows makes a healthy `pmd` exit as "already
/// running". A retry cannot weaken the singleton: a real owner holds the lock for its whole life.
pub fn acquire_with_retry(
    lock_path: &Path,
    tries: u32,
    delay: std::time::Duration,
) -> io::Result<Option<ProjectLease>> {
    for attempt in 1..=tries.max(1) {
        match try_acquire(lock_path)? {
            Some(l) => return Ok(Some(l)),
            None if attempt < tries => std::thread::sleep(delay),
            None => {}
        }
    }
    Ok(None)
}

/// Is somebody holding the lock at `path` RIGHT NOW? A read-only liveness probe:
/// - `Ok(None)` — the file does not exist, so nobody has ever taken this lock here.
/// - `Ok(Some(true))` — a live process holds it.
/// - `Ok(Some(false))` — the file exists but the lock is FREE (the holder exited).
/// - `Err(_)` — the probe itself failed. Callers MUST NOT read an error as "held".
///
/// MUST NOT create the file. Several pmtui tests use "the singleton lock file exists" as the
/// observable proof that an `ensure_daemon` ran, so a probe that created it would invalidate them
/// silently.
///
/// RESIDUAL RACE (deliberate): flock has no peek, so a free lock is held by this probe for the
/// µs between `flock` and `Unlock`. Mitigated on the OTHER side, by [`acquire_with_retry`].
/// `fcntl(F_GETLK)` IS a true peek but a DIFFERENT lock namespace — it cannot see an `flock`.
pub fn is_held(path: &Path) -> io::Result<Option<bool>> {
    let file = match OpenOptions::new().read(true).open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    // Taking it proves it was FREE: release at once, to keep the probe's own hold minimal.
    lock_outcome(flock(&file, FlockOperation::NonBlockingLockExclusive)).map(|taken| {
        if taken {
            let _ = flock(&file, FlockOperation::Unlock);
        }
        Some(!taken)
    })
}

#[cfg(test)]
mod tests;
