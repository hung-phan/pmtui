//! Replacing a running process with the build that is now on disk.
//!
//! An update writes new binaries; the loaded processes keep running the old image. Both
//! binaries need the same two things, so they live here: noticing the file underneath changed,
//! and becoming it. pmtui re-execs because it RAN the installer; pmd cannot be told — one pmd
//! owns one socket, so no dashboard has authority over another pair's daemon — so it watches.

use std::path::{Path, PathBuf};

/// Which file an executable path currently resolves to: `(device, inode)`.
///
/// NOT the mtime: `install.sh` `mv -f`s a staged download into place, so the replacement is a
/// rename and no reader can see a half-written binary. `None` when the path cannot be stat'ed,
/// which reads as "nothing to compare" below — never as "it changed", which would be a restart
/// loop driven by a permissions error.
pub fn identity(exe: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(exe).ok()?;
    Some((meta.dev(), meta.ino()))
}

/// The running executable, or an empty path when the kernel will not say.
///
/// An empty path fails every `stat` and every `exec`, rather than guessing a name on `PATH`.
pub fn current_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// Whether `exe` is now a different file than `baseline` recorded.
///
/// Two `None`s compare equal, so a process that cannot stat itself never restarts.
pub fn replaced(exe: &Path, baseline: Option<(u64, u64)>) -> bool {
    match (baseline, identity(exe)) {
        (Some(before), Some(now)) => before != now,
        _ => false,
    }
}

/// Replace this process with `exe`, keeping the arguments it was given.
///
/// RETURNS ONLY ON FAILURE. Arguments carry over so a scratch `--registry`/`--socket` process
/// comes back as itself. Callers holding the terminal must hand it back FIRST: the new image
/// builds its own alternate screen, and exec'ing out of the old one leaves a screen nothing
/// will pop. Rust opens files `CLOEXEC`, so the exec releases the singleton it is replacing.
pub fn relaunch(exe: &Path) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .exec()
}

/// Become the build on disk if it replaced the one running, logging both outcomes as `who`.
///
/// A failure is logged and execution continues: for a daemon, the sessions it supervises outrank
/// the build it runs. The pre-exec line goes out first because afterwards nobody can log it.
pub fn refresh_or_log(exe: &Path, baseline: Option<(u64, u64)>, who: &str) {
    if !replaced(exe, baseline) {
        return;
    }
    eprintln!("{who}: a new build replaced {} — restarting", exe.display());
    let failure = relaunch(exe);
    eprintln!("{who}: could not restart onto the new build ({failure}) — carrying on");
}

#[cfg(test)]
mod tests;
