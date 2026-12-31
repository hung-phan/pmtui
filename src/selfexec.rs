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

/// Whether THIS process is running an image the path it came from no longer holds.
///
/// Needs no baseline, unlike [`replaced`]: `/proc/self/exe` is a magic link the kernel resolves to
/// the RUNNING image — even after that file is unlinked — so stat'ing it and stat'ing the path give
/// "what I am" and "what is there now". Measured against a really-replaced binary: `33:33669057`
/// running against `33:33669062` on disk, with `readlink` reporting `(deleted)`.
///
/// WHY IT EXISTS. A role holder keeps its lease for a process life, so an upgrade plus a
/// file-format change wedges it: it parses a new file with the old structs and every firing fails.
/// Measured on a live fleet — a `pmtui broker --drain` from 16:59:59 against a binary replaced at
/// 19:09:59 and a schedules file rewritten at 19:12:56, where five scheduled occurrences failed with
/// a message naming only the file. So this is asked ON A READ FAILURE, never on a timer.
///
/// DIAGNOSTIC ONLY, and that bound is deliberate. It decides no cleanup and ends no process: an
/// answer of `false` costs a person nothing but the hint. `/proc` visibility is not a reliable fact
/// about another namespace — `pmtui-codex` measured a live server reading as absent across one — so
/// nothing destructive may ever read this. → `docs/decisions.md`, "proc is a hint about this
/// process, never evidence about another".
///
/// `false` whenever either stat fails, so a permissions error is never read as a replacement.
pub fn running_a_replaced_binary() -> bool {
    let (Some(running), Some(on_disk)) = (
        identity(Path::new("/proc/self/exe")),
        identity(&current_exe()),
    ) else {
        return false;
    };
    running != on_disk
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
