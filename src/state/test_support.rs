//! Making a just-written file an executable a test can run IMMEDIATELY.
//!
//! A fresh executable cannot be exec'd while any live process holds a write descriptor to its
//! inode, and `cargo test` forks children on other threads throughout a run: a child forked in the
//! instant between a thread's `write` and its `close` inherits that descriptor and keeps it until
//! it execs, so an exec in that window fails `ETXTBSY`.
//!
//! Measured: `cargo test --lib` failed this way in 3 of 4 runs across four different
//! `remote::tests::fleet` tests, and once in the binary crate's `remote_gates`. Every one of them
//! already used its own temporary directory and its own file name — which is why a unique name was
//! not the answer: the race is per-INODE. → `docs/decisions.md`, "a stub nobody can exec yet is not
//! a failure".
//!
//! The `pmtui` binary is a separate crate and cannot see this `#[cfg(test)]` module, so its tests
//! keep their own copy in `src/bin/pmtui/tests/mod.rs`. The `integration` target reaches THIS file
//! through `#[path]` (`tests/integration/main.rs`).

use std::path::Path;

/// Make `path` executable, on an inode no descriptor in this process has ever named.
///
/// Drop-in for the `set_permissions(…0o755)` that follows a `std::fs::write` of a script: the
/// written file is RENAMED aside, so any inherited descriptor follows it there, and a child `cp`
/// creates a brand new inode under the original name. Panics on failure — a test fixture that
/// cannot be built is not a condition to report.
pub fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let written = path.with_extension("written");
    std::fs::rename(path, &written).expect("move the written stub aside");
    let copied = std::process::Command::new("cp")
        .arg(&written)
        .arg(path)
        .status()
        .expect("cp runs");
    assert!(
        copied.success(),
        "cp {} -> {}",
        written.display(),
        path.display()
    );
    // `chmod` opens nothing, so it cannot reintroduce a descriptor a fork could inherit.
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("make the stub executable");
}
