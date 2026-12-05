//! Telling a present human from a tmux client nobody is behind.
//!
//! `arm_parent_death` closes this with the kernel, but only on Linux, so `has_clients` cannot
//! trust a client's mere existence. Correcting the READ rather than reaping covers all eight
//! callers with no write that could evict a human mid-keystroke.
//!
//! `PPID == 1` is the one guess here: a deliberately orphaned attach (`nohup`, `setsid`) reads
//! the same. Every other unknown fails safe — an unreadable ppid counts as a human.
//! See `docs/decisions.md` for the measurements.

use std::process::Command;

/// The pid tmux reports per attached client, one per line. A blank line is never a pid, so a
/// detached session's empty output collapses to an empty iterator.
pub(super) fn client_pids(stdout: &str) -> impl Iterator<Item = i32> + '_ {
    stdout.lines().filter_map(|l| l.trim().parse::<i32>().ok())
}

/// Whether the process that spawned this client is gone, so it holds the session for nobody.
///
/// An unreadable parent (`None`) counts as a human: refusing to nudge is recoverable, typing over
/// somebody is not.
pub(super) fn is_orphan(pid: i32, ppid_of: impl Fn(i32) -> Option<i32>) -> bool {
    ppid_of(pid) == Some(1)
}

/// Whether any client has a live parent, i.e. whether a human is really attached.
pub(super) fn any_live(stdout: &str, ppid_of: impl Fn(i32) -> Option<i32> + Copy) -> bool {
    client_pids(stdout).any(|pid| !is_orphan(pid, ppid_of))
}

/// A process's parent pid. `None` when it cannot be read (⇒ treated as a human); `Some(1)` when
/// the pid is gone, which holds nothing and so answers like an orphan.
///
/// `ps` rather than `/proc`: this module exists because the platforms differ, and `/proc` would
/// close the gap only where it is already closed.
pub(super) fn ppid_via_ps(pid: i32) -> Option<i32> {
    let out = Command::new("ps")
        .arg("-o")
        .arg("ppid=")
        .arg("-p")
        .arg(pid.to_string())
        .output()
        .ok()?;
    if !out.status.success() {
        return Some(1);
    }
    parse_ppid(&String::from_utf8_lossy(out.stdout.as_slice()))
}

/// The pid in a `ps -o ppid=` body, which arrives space-padded.
pub(super) fn parse_ppid(stdout: &str) -> Option<i32> {
    stdout.trim().parse::<i32>().ok()
}
