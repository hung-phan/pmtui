//! Reading a file another process writes: what each hazard answers.
//!
//! Every assertion here is about a file an AGENT or a WORKER controls, so each one names the
//! failure it prevents rather than the branch it covers.

use crate::state::{open_unblocking, read_bounded};

/// AN ORDINARY FILE UNDER THE BOUND IS READ WHOLE. The guards are a bound, not a wall.
#[test]
fn a_regular_file_within_the_bound_is_read() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("report.json");
    std::fs::write(&path, b"{\"seq\":1}").unwrap();

    assert_eq!(
        read_bounded(&path, 64).as_deref(),
        Some(&b"{\"seq\":1}"[..])
    );
}

/// EXACTLY AT THE BOUND IS ACCEPTED, one byte over is not. `take(max + 1)` plus `> max` is what
/// makes those two distinguishable at all; `take(max)` would silently truncate instead.
#[test]
fn the_bound_is_inclusive_and_one_byte_over_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("report.json");

    std::fs::write(&path, b"12345678").unwrap();
    assert!(
        read_bounded(&path, 8).is_some(),
        "a file exactly at the bound is readable"
    );

    std::fs::write(&path, b"123456789").unwrap();
    assert!(
        read_bounded(&path, 8).is_none(),
        "one byte over is refused, not truncated — a truncated JSON would read as malformed, \
         which is a different and misleading answer"
    );
}

/// A MISSING FILE IS THE SAME ANSWER AS AN UNTRUSTWORTHY ONE, deliberately: every caller treats a
/// file it cannot trust the way it treats a file that is not there.
#[test]
fn a_missing_file_reads_as_nothing() {
    let d = tempfile::tempdir().unwrap();
    assert!(read_bounded(&d.path().join("absent.json"), 64).is_none());
}

/// A DIRECTORY IS NOT A REPORT. It opens fine, so only the regular-file test refuses it.
#[test]
fn a_directory_in_place_of_the_file_reads_as_nothing() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("report.json");
    std::fs::create_dir(&path).unwrap();

    assert!(read_bounded(&path, 64).is_none());
}

/// A FIFO IS REFUSED WITHOUT WAITING FOR A WRITER — the hazard this module exists for. `O_RDONLY`
/// on a named pipe blocks in the OPEN until someone writes, so a plain `File::open` wedges the
/// thread: pmd's sweep stops for every session it drives, and the dashboard's frame stops too.
/// `O_NONBLOCK` returns at once and the regular-file test then refuses it.
///
/// THIS TEST HANGS rather than fails if `open_unblocking` loses that flag. That is the honest
/// signal: a wedged sweep is what the product would do.
#[test]
#[cfg(unix)]
fn a_fifo_is_refused_rather_than_waited_on() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("report.json");
    let status = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("mkfifo runs");
    assert!(status.success(), "mkfifo {}", path.display());

    assert!(
        read_bounded(&path, 64).is_none(),
        "a FIFO is not a readable report"
    );
    assert!(
        open_unblocking(&path).is_ok(),
        "and the open itself SUCCEEDS without blocking — it is the regular-file test that \
         refuses, which is only reachable because the open returned"
    );
}

/// A SYMLINK IS REFUSED BY THE OPEN ITSELF (`NOFOLLOW`), so a planted link cannot make a reader
/// open a file outside the session's own directory.
#[test]
#[cfg(unix)]
fn a_symlink_is_not_followed() {
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("elsewhere.json");
    std::fs::write(&real, b"{}").unwrap();
    let link = d.path().join("report.json");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    assert!(
        open_unblocking(&link).is_err(),
        "the open refuses a symlink outright"
    );
    assert!(read_bounded(&link, 64).is_none());
    assert!(
        read_bounded(&real, 64).is_some(),
        "and the file it pointed at is still readable by its own name"
    );
}
