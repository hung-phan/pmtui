//! When pmd starts a drain broker for a waiting scheduled request, and how detached it is.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::drain::{DRAIN_BACKOFF, Drains};

fn request(registry: &Path) {
    let dir = agent_manager::spawn::requests_dir(&agent_manager::scheduler::request_root(registry));
    std::fs::create_dir_all(&dir).unwrap();
    let id = "00000000-0000-4000-8000-000000000000";
    std::fs::write(agent_manager::spawn::request_path(&dir, id), "{}").unwrap();
}

/// One pass at `now`, returning the argv of each launch it attempted. Nothing is spawned.
fn pass(drains: &mut Drains, registry: &Path, now: Instant) -> Vec<Vec<String>> {
    let mut attempts = Vec::new();
    drains.reconcile(
        registry,
        "sock",
        now,
        &|| Some(PathBuf::from("/opt/am/pmtui")),
        &mut |command: &mut Command| {
            attempts.push(
                std::iter::once(command.get_program())
                    .chain(command.get_args())
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect(),
            );
            Err(ErrorKind::Other.into())
        },
    );
    attempts
}

#[test]
fn a_waiting_request_starts_one_drain_per_backoff_window() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    let mut drains = Drains::default();
    let start = Instant::now();

    let path = registry.to_str().unwrap();
    let expected = [
        "/opt/am/pmtui",
        "broker",
        "--drain",
        "--registry",
        path,
        "--socket",
        "sock",
    ];
    assert_eq!(pass(&mut drains, &registry, start), [expected]);
    let inside = start + DRAIN_BACKOFF - Duration::from_millis(1);
    assert!(pass(&mut drains, &registry, inside).is_empty());
}

/// A request no drain claimed is still on disk, so the next window tries again.
#[test]
fn a_stranded_request_is_retried_when_the_backoff_expires() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    let mut drains = Drains::default();
    let start = Instant::now();

    assert_eq!(pass(&mut drains, &registry, start).len(), 1);
    assert_eq!(pass(&mut drains, &registry, start + DRAIN_BACKOFF).len(), 1);
}

#[test]
fn an_empty_request_directory_starts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    let mut drains = Drains::default();
    assert!(pass(&mut drains, &registry, Instant::now()).is_empty());

    std::fs::create_dir_all(agent_manager::spawn::requests_dir(
        &agent_manager::scheduler::request_root(&registry),
    ))
    .unwrap();
    assert!(pass(&mut drains, &registry, Instant::now()).is_empty());
}

#[test]
fn a_missing_pmtui_is_refused_and_waits_for_the_next_window() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    let mut drains = Drains::default();
    let start = Instant::now();
    // A `Cell`, because the resolver is a `&dyn Fn`: the production one reads the running
    // executable's path and has nothing to mutate.
    let resolved = std::cell::Cell::new(0u32);
    for _ in 0..2 {
        drains.reconcile(
            &registry,
            "sock",
            start,
            &|| {
                resolved.set(resolved.get() + 1);
                None
            },
            &mut |_: &mut Command| panic!("nothing to launch"),
        );
    }
    assert_eq!(resolved.get(), 1);
}

/// `/bin/sh` stands in for pmtui: it cannot open a script named `broker`, says so, and exits.
#[test]
fn a_drain_leads_its_own_group_logs_beside_the_registry_and_is_reaped() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    let mut drains = Drains::default();
    let start = Instant::now();
    drains.reconcile(
        &registry,
        "sock",
        start,
        &|| Some(PathBuf::from("/bin/sh")),
        &mut |command: &mut Command| command.spawn(),
    );

    let pid = rustix::process::Pid::from_child(&drains.children[0]);
    assert_eq!(rustix::process::getpgid(Some(pid)).unwrap(), pid);

    let deadline = Instant::now() + Duration::from_secs(10);
    while !drains.children.is_empty() {
        assert!(Instant::now() < deadline, "the drain was never reaped");
        std::thread::sleep(Duration::from_millis(10));
        pass(&mut drains, &registry, start);
    }
    let log = std::fs::read_to_string(dir.path().join("pmd.log")).unwrap();
    assert!(log.contains("broker"), "{log:?}");
}

/// Write `state` as the receipt of the one request [`request`] makes.
fn answered(registry: &Path, state: agent_manager::spawn::ReceiptState) {
    answered_as(registry, state, agent_manager::registry::LaunchKind::Job)
}

/// [`answered`] for a receipt of `kind`.
fn answered_as(
    registry: &Path,
    state: agent_manager::spawn::ReceiptState,
    kind: agent_manager::registry::LaunchKind,
) {
    let dir = agent_manager::spawn::requests_dir(&agent_manager::scheduler::request_root(registry));
    let id = "00000000-0000-4000-8000-000000000000";
    agent_manager::spawn::write_receipt(
        &dir,
        &agent_manager::spawn::SpawnReceipt {
            schema_version: agent_manager::spawn::RECEIPT_SCHEMA_VERSION,
            request_id: id.into(),
            state,
            claimed_by: Some("pid:1".into()),
            session: None,
            launch_state: None,
            error: None,
            next_action: None,
            args_hash: None,
            result: None,
            updated_at: 0,
            work: None,
            kind,
        },
    )
    .unwrap();
}

/// A FINISHED REQUEST IS NOT WAITING WORK. Its file stays on disk for `spawn::RETENTION_SECS`,
/// seven days, so a condition of "the directory holds a request" would start a drain every backoff
/// window for a week after each daily task. `Ready` still counts, because for a JOB the receipt
/// goes final when the child came UP and the run is what happens next.
#[test]
fn a_request_that_is_already_answered_starts_nothing() {
    use agent_manager::spawn::ReceiptState;

    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    let start = Instant::now();

    for (state, starts, note) in [
        (ReceiptState::Ready, true, "a job's run is still going"),
        (ReceiptState::OutcomeUnknown, true, "it is still swept"),
        (ReceiptState::Done, false, "finished"),
        (ReceiptState::Failed, false, "finished"),
        (ReceiptState::Cancelled, false, "finished"),
        (ReceiptState::EndedWithoutResult, false, "finished"),
        (
            ReceiptState::NeedsHuman,
            false,
            "a person owes this, not a broker",
        ),
        (
            ReceiptState::NeedsAttention,
            false,
            "that launch asked for a person, and waiting for one never frees the lease",
        ),
    ] {
        answered(&registry, state);
        // A FRESH `Drains` for each, so the backoff of the previous case cannot be the reason.
        let attempted = !pass(&mut Drains::default(), &registry, start).is_empty();
        assert_eq!(attempted, starts, "{state:?}: {note}");
    }
}

/// A FAILED READ IS NOT AN EMPTY DIRECTORY. `App::refresh` loads the registry with
/// `unwrap_or_default`, so "could not look" reading as "nothing to do" is the mistake this whole
/// module exists to avoid: a broker with running jobs would look finished.
#[test]
fn a_requests_directory_that_cannot_be_read_is_work_not_quiet() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    let requests =
        agent_manager::spawn::requests_dir(&agent_manager::scheduler::request_root(&registry));
    std::fs::create_dir_all(requests.parent().unwrap()).unwrap();
    // A regular FILE where the directory belongs: `list_requests` answers one `Skipped`.
    std::fs::write(&requests, "not a directory").unwrap();

    assert!(
        !pass(&mut Drains::default(), &registry, Instant::now()).is_empty(),
        "an unreadable requests directory must start a broker, not be read as drained"
    );
}

/// An unreadable session list is not "no work" either, and it must not panic.
#[test]
fn an_unreadable_session_list_starts_nothing_and_does_not_panic() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    std::fs::write(&registry, "{ not json").unwrap();

    assert!(
        pass(&mut Drains::default(), &registry, Instant::now()).is_empty(),
        "it waits for the next window rather than concluding anything"
    );
}

/// `Ready` IS AN ENDING FOR A CHAT CHILD and is not one for a job. Without the distinction a
/// session spawn's receipt would keep pmd starting a drain for the seven days its request file
/// lives, each one taking the broker lease to discover it has nothing to do.
#[test]
fn a_chat_child_that_came_up_is_finished_but_a_job_is_not() {
    use agent_manager::registry::LaunchKind;
    use agent_manager::spawn::ReceiptState;

    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    let start = Instant::now();

    for (kind, starts) in [(LaunchKind::Chat, false), (LaunchKind::Job, true)] {
        answered_as(&registry, ReceiptState::Ready, kind);
        let attempted = !pass(&mut Drains::default(), &registry, start).is_empty();
        assert_eq!(attempted, starts, "{kind:?} at Ready");
    }
}

/// A LOG THAT CANNOT BE OPENED IS NOT A REASON TO SKIP THE DRAIN. The registry's directory can be
/// gone while its path is still configured, and the task still has to run.
#[test]
fn a_drain_starts_even_when_its_log_cannot_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    request(&registry);
    // The requests live under the registry's own path, so they survive; `pmd.log` would be written
    // beside a registry whose directory is read-only.
    let mut perms = std::fs::metadata(dir.path()).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        perms.set_mode(0o500);
    }
    std::fs::set_permissions(dir.path(), perms).unwrap();

    let attempted = !pass(&mut Drains::default(), &registry, Instant::now()).is_empty();

    let mut back = std::fs::metadata(dir.path()).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        back.set_mode(0o700);
    }
    std::fs::set_permissions(dir.path(), back).unwrap();
    assert!(
        attempted,
        "an unwritable log never stops the task from running"
    );
}
