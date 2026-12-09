//! Reading a file another process writes, without letting it choose how long we wait.
//!
//! Every file in `.project-state/` that an AGENT or a WORKER writes is read by pmd on its sweep
//! and by pmtui on its frame. A plain [`std::fs::File::open`] on one of them is a hazard rather
//! than a convenience:
//!
//! - **A FIFO blocks in `open`, not in the read.** `O_RDONLY` on a named pipe waits for a writer,
//!   so `mkfifo needs-you.json` wedges the sweep thread before any `is_file` check can run —
//!   measured, not inferred. `O_NONBLOCK` returns immediately, and the regular-file test can then
//!   refuse it.
//! - **A symlink points anywhere.** `NOFOLLOW` refuses one outright rather than reading whatever
//!   it names.
//! - **An unbounded file is read into memory in full**, on the UI thread for the dashboard's
//!   readers.
//!
//! `checkpoint.json` has had exactly these guards since it was introduced and `doctor` carries a
//! second copy; this module is the one implementation, so the next reader of a worker-written file
//! inherits it instead of rediscovering the hazard. → `docs/decisions.md`.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Open `path` for reading WITHOUT waiting on whoever writes it.
///
/// `NONBLOCK` is the load-bearing flag: it is what makes a FIFO return instead of hanging, so the
/// caller's regular-file check is reachable at all. `NOFOLLOW` refuses a symlink, and `CLOEXEC`
/// keeps the descriptor out of every child this process spawns.
#[cfg(unix)]
pub fn open_unblocking(path: &Path) -> std::io::Result<File> {
    use rustix::fs::{Mode, OFlags};

    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| std::io::Error::from_raw_os_error(error.raw_os_error()))?;
    Ok(fd.into())
}

#[cfg(not(unix))]
pub fn open_unblocking(path: &Path) -> std::io::Result<File> {
    File::open(path)
}

/// `path`'s bytes, or `None` when it is absent, is not a REGULAR FILE, or weighs more than `max`.
///
/// THE THREE ANSWERS ARE ONE ANSWER on purpose: every caller treats a file it cannot trust the
/// same way it treats a file that is not there, and a reader that distinguished them would have to
/// decide what to do about a FIFO — which is a question about an attacker, not about a session.
pub fn read_bounded(path: &Path, max: u64) -> Option<Vec<u8>> {
    let file = open_unblocking(path).ok()?;
    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return None;
    }
    let mut bytes = Vec::new();
    // `max + 1` so the over-size case is distinguishable from one that exactly fits.
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}
