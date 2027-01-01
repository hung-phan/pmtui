use super::*;
use std::ffi::OsStr;

#[test]
fn daemon_lock_path_sits_beside_the_registry() {
    let path = daemon_lock_path(Path::new("/home/u/.config/pmd/registry.json"), "pmd");

    assert_eq!(path.parent(), Some(Path::new("/home/u/.config/pmd")));
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("pmd-pmd-")
    );
}

#[test]
fn daemon_lock_path_falls_back_to_cwd_when_registry_has_no_parent() {
    let path = daemon_lock_path(Path::new("registry.json"), "pmd");

    assert_eq!(path.parent(), Some(Path::new(".")));
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("pmd-pmd-")
    );
}

#[test]
fn daemon_lock_path_differs_by_socket() {
    let registry = Path::new("/home/u/.config/pmd/registry.json");

    assert_ne!(
        daemon_lock_path(registry, "pmd"),
        daemon_lock_path(registry, "alt")
    );
}

#[test]
fn registry_scoped_locks_distinguish_registry_files_in_the_same_directory() {
    let first = Path::new("/home/u/.config/pmd/a.json");
    let second = Path::new("/home/u/.config/pmd/b.json");

    assert_ne!(
        daemon_lock_path(first, "shared"),
        daemon_lock_path(second, "shared")
    );
    assert_ne!(
        daemon_stop_path(first, "shared"),
        daemon_stop_path(second, "shared")
    );
    assert_ne!(
        pmtui_lock_path(first, "shared"),
        pmtui_lock_path(second, "shared")
    );
}

#[test]
fn socket_owner_lock_is_global_for_a_socket() {
    assert_eq!(
        socket_owner_lock_path("shared"),
        socket_owner_lock_path("shared"),
        "one tmux socket may have only one pmd owner"
    );
}

#[test]
fn pmtui_lock_is_beside_the_registry_and_distinct_from_pmd() {
    let registry = Path::new("/home/u/.config/pmd/registry.json");
    let pmtui = pmtui_lock_path(registry, "pmd");

    assert_eq!(pmtui.parent(), Some(Path::new("/home/u/.config/pmd")));
    assert!(
        pmtui
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("pmtui-pmd-")
    );
    assert_ne!(
        pmtui,
        daemon_lock_path(registry, "pmd"),
        "pmtui and pmd must not share a lock"
    );
    assert_ne!(
        pmtui_lock_path(registry, "pmd"),
        pmtui_lock_path(registry, "alt")
    );
}

#[test]
fn lock_path_sanitizes_socket_names_without_merging_scopes() {
    let registry = Path::new("/home/u/.config/pmd/registry.json");
    let slash = daemon_lock_path(registry, "team/socket:1");
    let question = daemon_lock_path(registry, "team?socket:1");

    assert!(
        slash
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("pmd-team-socket-1-")
    );
    assert_ne!(
        slash, question,
        "the hash must preserve sockets that sanitize to the same filename prefix"
    );
}

#[test]
fn lock_path_uses_a_readable_name_for_an_empty_socket() {
    let path = daemon_lock_path(Path::new("/home/u/.config/pmd/registry.json"), "");

    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("pmd-socket-")
    );
}

#[test]
fn runtime_lock_root_prefers_nonempty_xdg_runtime_directory() {
    let root = runtime_lock_root_from(
        Some(OsStr::new("/run/user/1000")),
        Some(OsStr::new("/home/u")),
        Path::new("/tmp"),
    );

    assert_eq!(root, Path::new("/run/user/1000/agent-manager"));
}

#[test]
fn runtime_lock_root_falls_back_from_empty_xdg_to_home() {
    let root = runtime_lock_root_from(
        Some(OsStr::new("")),
        Some(OsStr::new("/home/u")),
        Path::new("/tmp"),
    );

    assert_eq!(root, Path::new("/home/u/.cache/agent-manager/locks"));
}

#[test]
fn runtime_lock_root_falls_back_from_empty_home_to_temp_directory() {
    let root = runtime_lock_root_from(None, Some(OsStr::new("")), Path::new("/private/tmp"));

    assert_eq!(root, Path::new("/private/tmp/agent-manager-locks"));
}

#[test]
fn the_spawn_broker_lock_is_keyed_by_the_registry_alone() {
    assert_eq!(
        spawn_broker_lock_path(Path::new("/home/u/.config/pmd/registry.json")),
        Path::new("/home/u/.config/pmd/registry.json.spawn-broker.lock")
    );
    // A BARE NAME IS RESOLVED AGAINST THE CURRENT DIRECTORY, so the lock is named from one
    // spelling whether or not the file exists yet.
    let here = std::fs::canonicalize(".").unwrap();
    assert_eq!(
        spawn_broker_lock_path(Path::new("registry.json")),
        here.join("registry.json.spawn-broker.lock")
    );
}

/// AN ALIAS TO THE REGISTRY IS NOT A SECOND FLEET. Proven by HOLDING the lease under one spelling
/// and probing the other, because two equal strings would not prove the kernel agrees — a lock is
/// per inode, and what is asserted here is that both spellings reach one inode.
#[test]
fn a_symlinked_registry_shares_the_broker_lease_with_its_target() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real/registry.json");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "{}").unwrap();
    let alias = dir.path().join("alias.json");
    std::os::unix::fs::symlink(&real, &alias).unwrap();

    let held = try_acquire(&spawn_broker_lock_path(&real)).unwrap();
    assert!(held.is_some(), "the target's spelling takes the lease");
    assert_eq!(
        is_held(&spawn_broker_lock_path(&alias)).unwrap(),
        Some(true),
        "the alias must see the lease its target holds, or both would broker"
    );
    assert_eq!(
        broker_waiters_path(&alias),
        broker_waiters_path(&real),
        "and ask for it through one waiters file"
    );
}

/// A HASHED NAME KEEPS THE LITERAL SPELLING, which is the deliberate asymmetry with every sibling
/// path, and this test exists so nobody "finishes the job" without reading why.
///
/// Resolving a hash RENAMES the lock, so a new build cannot see the singleton a running old one
/// holds. A sibling path has no such cost: it lands in the registry's own directory, so under a
/// symlinked directory both spellings already name one inode. The price is that a FILE alias still
/// gets a singleton per spelling — two dashboards, which a person can see, rather than a silent
/// split. → `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
#[test]
fn a_hashed_lock_name_is_not_resolved_so_an_upgrade_keeps_seeing_it() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real/registry.json");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "{}").unwrap();
    let alias = dir.path().join("alias.json");
    std::os::unix::fs::symlink(&real, &alias).unwrap();

    assert_ne!(
        pmtui_lock_path(&alias, "am"),
        pmtui_lock_path(&real, "am"),
        "a hashed name follows the spelling it was given, on purpose"
    );
    assert_ne!(
        pmtui_lock_path(&real, "am"),
        pmtui_lock_path(&real, "other"),
        "and the socket still separates two dashboards on one registry"
    );
    // The sibling paths are the ones that agree, and that is the whole split.
    assert_eq!(
        spawn_broker_lock_path(&alias),
        spawn_broker_lock_path(&real)
    );
}

/// A REGISTRY THAT DOES NOT EXIST YET STILL COLLAPSES ITS DIRECTORY. The first run creates the
/// file, so resolving the file alone would leave every path on that run derived from the alias.
#[test]
fn an_absent_registry_under_an_aliased_directory_still_resolves() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir_all(&real).unwrap();
    let alias = dir.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();

    assert_eq!(
        canonical_registry(&alias.join("registry.json")),
        canonical_registry(&real.join("registry.json")),
    );
}

/// A path nothing can resolve is returned unchanged, so a caller reports the real error instead of
/// one about a path this function invented.
#[test]
fn an_unresolvable_registry_keeps_its_spelling() {
    assert_eq!(
        canonical_registry(Path::new("/no/such/dir/registry.json")),
        Path::new("/no/such/dir/registry.json")
    );
    assert_eq!(canonical_registry(Path::new("/")), Path::new("/"));
}

/// A BARE NAME RESOLVES THE SAME BEFORE AND AFTER THE FILE EXISTS. Its parent is the empty path,
/// which `canonicalize` refuses, so an earlier form kept the spelling while the file was absent and
/// went absolute on the first write — two sets of hashed names for one run.
#[test]
fn a_bare_registry_name_resolves_against_the_current_directory() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = std::fs::canonicalize(dir.path()).unwrap();
    let absent = canonical_registry(&cwd.join("registry.json"));

    assert!(absent.is_absolute());
    assert_eq!(absent, cwd.join("registry.json"));
    std::fs::write(cwd.join("registry.json"), "{}").unwrap();
    assert_eq!(
        canonical_registry(&cwd.join("registry.json")),
        absent,
        "the first write must not change the spelling every lock is named from"
    );
}
