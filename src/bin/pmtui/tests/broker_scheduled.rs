//! A scheduled task's request lives under [`scheduler::request_root`], which no row owns. The broker
//! claims, starts, harvests and answers it like an agent's, and its job row has no parent.

use super::spawn_broker::{Broker, args};
use super::*;
use agent_manager::registry::LaunchKind;
use agent_manager::scheduler;
use agent_manager::spawn::{self, ErrorCode, ReceiptState, SpawnArgs, SpawnReceipt, SpawnRequest};

const REQ: &str = "0b6f4a52-3c1d-4f7e-9a80-5e2d7c91b3a4";

fn requests(b: &Broker) -> PathBuf {
    spawn::requests_dir(&scheduler::request_root(&b.registry))
}

/// The shared fixture, with the SCHEDULER'S OWN SERVER played by the same fake terminal.
///
/// A scheduled job launches on [`scheduler::job_socket`] rather than the dashboard's own socket, so
/// the broker reaches its pane through `driver_for_socket`; pointing that at this fixture's one
/// pane keeps a single terminal for the whole lifecycle to be asserted against.
fn broker() -> Broker {
    let mut b = super::spawn_broker::broker();
    let pane = b.pane.clone();
    b.app.driver_for_socket = Box::new(move |_| Box::new(pane.clone()));
    b
}

/// A folder outside every session's root, which an agent's request could not name.
fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// Write the human's schedule file, which is what AUTHORISES a folder.
///
/// A scheduled request cannot authorise its own folder: it is confined by its own `dir`, a job runs
/// as the same user and can write this request directory, and the two together would make "start an
/// agent in any directory" one dropped file away. Every test that expects a request to START must
/// seed the entry a human would have written.
fn authorise(b: &Broker, folder: &Path) {
    agent_manager::state::write_json_atomic(
        &scheduler::schedules_path(&b.registry),
        &scheduler::Schedules {
            entries: vec![scheduler::ScheduleEntry {
                tz_offset_secs: None,
                id: "entry-1".into(),
                folder: folder.to_path_buf(),
                cron: "0 9 * * *".into(),
                task: "sweep the logs".into(),
                agent: None,
                model: None,
                enabled: true,
            }],
            ..Default::default()
        },
    )
    .unwrap();
}

fn publish(b: &Broker, dir: Option<&Path>) {
    let request = SpawnRequest {
        schema_version: spawn::SCHEMA_VERSION,
        request_id: REQ.into(),
        // What pmd puts here is the schedule ENTRY's id, which names no session.
        parent_session: "entry-1".into(),
        created_at: 1_000,
        args: SpawnArgs {
            dir: dir.map(Path::to_path_buf),
            kind: LaunchKind::Job,
            ..args("sweep the logs")
        },
    };
    let published = spawn::publish_request(&requests(b), &request).unwrap();
    assert_eq!(published, spawn::Publish::Published);
}

fn receipt(b: &Broker) -> Option<SpawnReceipt> {
    spawn::read_receipt(&requests(b), REQ).unwrap()
}

fn scheduled_rows(b: &Broker) -> Vec<ProjectEntry> {
    let mut rows = Registry::load(&b.registry).unwrap().projects;
    rows.retain(|row| row.launch.is_some());
    rows
}

#[test]
fn a_scheduled_request_starts_a_job_with_no_parent_in_its_folder() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));

    b.settle();

    let rows = scheduled_rows(&b);
    assert_eq!(rows.len(), 1, "one child: {}", b.app.status);
    assert_eq!(rows[0].spawned_by, None, "no invented parent");
    assert_eq!(rows[0].root, std::fs::canonicalize(folder.path()).unwrap());
    assert!(rows[0].enabled && rows[0].is_job());
    let receipt = receipt(&b).expect("answered in the scheduler root");
    assert_eq!(receipt.state, ReceiptState::Ready, "{receipt:?}");
    assert_eq!(receipt.session.unwrap().spawned_by, "");
    assert!(
        b.app.status.contains("from the scheduler"),
        "{}",
        b.app.status
    );
}

/// THE SERVER THE JOB LANDS ON IS THE SCHEDULER'S OWN, AND IT IS KEPT ANSWERING FIRST.
///
/// A scheduled task has no parent terminal, so on a shared server its pane is the only thing there
/// and the server exits with it — nothing then answers `observe_server`, the verdict never reaches
/// `ThisLaunchIsGone` and the finished row cannot be retired. `exit-empty off` is what keeps the
/// witness alive, it is SERVER-WIDE (so it cannot be set on the server a human attaches to), and the
/// ORDER matters: a job that exits before the option is in force takes the server with it.
/// → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done signal is
/// not evidence".
#[test]
fn a_scheduled_job_lands_on_the_scheduler_server_kept_answering_before_the_launch() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));

    b.settle();

    let socket = scheduler::job_socket(&b.registry);
    assert_ne!(socket, b.app.socket, "never the agent server");
    assert_eq!(
        scheduled_rows(&b)[0]
            .launch
            .as_ref()
            .and_then(|launch| launch.socket.clone()),
        Some(socket.clone()),
        "the row records where it ran, so every later reader probes that server"
    );
    assert_eq!(
        receipt(&b).and_then(|r| r.session).map(|s| s.socket),
        Some(socket),
        "and so does the receipt the parent would attach through"
    );
    assert_eq!(
        b.pane.keeps(),
        ["keep", "step"],
        "the option is in force before the job can exit"
    );
}

/// A SERVER THAT COULD NOT BE KEPT ANSWERING IS NOT A REFUSED LAUNCH. The job still runs; what is at
/// risk is only the attestation that retires its row afterwards, which is where this started — so
/// the line goes in the log rather than stopping the work.
#[test]
fn a_server_that_cannot_be_kept_answering_still_runs_the_job_and_says_so() {
    let mut b = broker();
    let server = FakePane::default().failing_keep_alive();
    let handle = server.clone();
    b.app.driver_for_socket = Box::new(move |_| Box::new(handle.clone()));
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));

    b.settle();

    assert_eq!(scheduled_rows(&b).len(), 1, "{}", b.app.status);
    assert_eq!(server.keeps(), ["keep", "step"], "it launched anyway");
    let log = std::fs::read_to_string(&b.app.status_log).unwrap();
    assert!(log.contains("may not outlive this job"), "{log}");
}

/// AN AGENT'S CHILD IS UNCHANGED: it has a parent terminal on the agent server, so that server
/// outlives it and already answers — and no server-wide option is touched for it.
#[test]
fn an_agents_child_stays_on_the_agent_server_with_nothing_kept_answering() {
    let mut b = broker();
    b.publish(REQ, args("do it"));

    b.settle();

    let child = Registry::load(&b.registry)
        .unwrap()
        .projects
        .into_iter()
        .find(|row| row.spawned_by.is_some())
        .expect("the agent's child");
    assert_eq!(
        child.launch.and_then(|launch| launch.socket),
        Some(b.app.socket.clone())
    );
    assert_eq!(b.pane.keeps(), ["step"], "no `exit-empty off` anywhere");
}

/// The one scheduled child reports `done`, and its terminal is gone.
fn finish_child(b: &Broker) {
    let row = scheduled_rows(b).remove(0);
    let paths = entry_state_paths(&row);
    std::fs::write(
        paths.job_log(),
        r#"{"type":"result","subtype":"success","result":"prose","structured_output":{"outcome":"done","summary":"swept"}}"#,
    )
    .unwrap();
    std::fs::write(paths.job_done_signal(), "0").unwrap();
    b.pane
        .0
        .alive
        .lock()
        .unwrap()
        .remove(&session_name(&row.id, &row.root));
}

/// A LOOKUP ERROR IS NOT "NOWHERE TO ANSWER": retiring on it deletes the only copy of the result.
#[test]
fn a_scheduled_result_is_kept_while_its_request_directory_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |dir: &Path, mode| {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    for moved_away in [false, true] {
        let mut b = broker();
        let folder = folder();
        authorise(&b, folder.path());
        publish(&b, Some(folder.path()));
        b.settle();
        let dir = requests(&b);
        let aside = dir.with_extension("aside");
        if moved_away {
            std::fs::rename(&dir, &aside).unwrap();
        } else {
            mode(&dir, 0o000);
        }
        finish_child(&b);

        b.app.refresh();
        let kept = scheduled_rows(&b).len();
        // Restored before any assert, so a failure still cleans the fixture up.
        if moved_away {
            std::fs::rename(&aside, &dir).unwrap();
        } else {
            mode(&dir, 0o700);
        }

        assert_eq!(kept, 1, "moved_away={moved_away}: {}", b.app.status);
        assert_eq!(receipt(&b).unwrap().state, ReceiptState::Ready);

        b.app.refresh();
        assert_eq!(receipt(&b).unwrap().state, ReceiptState::Done);
        assert!(scheduled_rows(&b).is_empty(), "the retry retires it");
    }
}

#[test]
fn a_finished_scheduled_job_is_answered_in_the_scheduler_root_and_retired() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    b.settle();
    finish_child(&b);

    b.app.refresh();

    let receipt = receipt(&b).expect("the durable answer");
    assert_eq!(receipt.state, ReceiptState::Done, "{receipt:?}");
    assert!(scheduled_rows(&b).is_empty(), "a done job retires its row");
}

#[test]
fn an_unelected_dashboard_claims_nothing_from_the_scheduler() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    b.app.dashboard_owner_nonce = None;

    b.app.refresh();
    b.step();

    assert!(b.app.spawn.jobs.is_empty());
    assert_eq!(receipt(&b), None);
    assert!(scheduled_rows(&b).is_empty());
}

#[test]
fn a_malformed_scheduled_request_is_answered_invalid() {
    let mut b = broker();
    std::fs::create_dir_all(requests(&b)).unwrap();
    std::fs::write(spawn::request_path(&requests(&b), REQ), "{not json").unwrap();

    b.step();

    let receipt = receipt(&b).expect("answered");
    assert_eq!(receipt.state, ReceiptState::Failed);
    assert_eq!(receipt.error.unwrap().code, ErrorCode::InvalidRequest);
    assert!(b.app.spawn.jobs.is_empty());
}

#[test]
fn a_scheduled_request_naming_no_folder_is_refused() {
    let mut b = broker();
    publish(&b, None);

    b.settle();

    let error = receipt(&b).and_then(|r| r.error).expect("refused");
    assert_eq!(error.code, ErrorCode::InvalidArgument, "{error:?}");
    assert!(error.message.contains("names no folder"), "{error:?}");
}

#[test]
fn a_claimed_scheduled_request_is_resumed_not_started_twice() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    // Claim, then stage: a row and an unfinished receipt, as a broker that died leaves them.
    b.step();
    b.step();
    assert_eq!(scheduled_rows(&b).len(), 1);

    // The same broker rediscovering must queue nothing new beside the job in flight.
    b.app.refresh();
    assert_eq!(b.app.spawn.jobs.len(), 1);
    // And one that lost the queue resumes the same row.
    b.app.spawn.jobs.clear();
    b.app.refresh();
    b.settle();

    assert_eq!(scheduled_rows(&b).len(), 1, "{}", b.app.status);
    assert_eq!(b.pane.steps().len(), 1, "launched once");
    assert_eq!(receipt(&b).unwrap().state, ReceiptState::Ready);
}

#[test]
fn a_staged_scheduled_row_whose_request_is_gone_is_discarded() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    b.step();
    b.step();
    assert_eq!(scheduled_rows(&b).len(), 1);
    std::fs::remove_file(spawn::request_path(&requests(&b), REQ)).unwrap();
    b.app.spawn.jobs.clear();
    b.app.spawn.recovered = false;

    b.settle();

    assert!(scheduled_rows(&b).is_empty(), "{}", b.app.status);
    assert!(b.pane.steps().is_empty(), "never launched");
    assert_eq!(receipt(&b).unwrap().state, ReceiptState::Failed);
}

#[test]
fn a_scheduled_receipt_whose_row_is_gone_is_answered() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    b.settle();
    let row = scheduled_rows(&b).remove(0);
    Registry::update(&b.registry, |reg| reg.projects.retain(|p| p.id != row.id)).unwrap();
    b.pane
        .0
        .alive
        .lock()
        .unwrap()
        .remove(&session_name(&row.id, &row.root));
    let mut old = receipt(&b).unwrap();
    old.updated_at -= crate::app::spawning::ORPHAN_GRACE_SECS + 1;
    spawn::write_receipt(&requests(&b), &old).unwrap();
    b.app.spawn.orphans_swept_ms = None;

    b.app.refresh();

    assert_eq!(receipt(&b).unwrap().state, ReceiptState::EndedWithoutResult);
}

#[test]
fn running_scheduled_jobs_count_against_the_live_child_ceiling() {
    let mut b = broker();
    b.app.projects = (0..spawn::MAX_LIVE_CHILDREN)
        .map(|n| {
            let mut view = crate::tests::view(&format!("job-{n}"), Posture::Working, vec![]);
            view.job = true;
            view.session_live = true;
            view
        })
        .collect();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));

    let registry = Registry::load(&b.registry).unwrap();
    b.app.discover_spawn_requests(&registry);

    assert!(b.app.spawn.jobs.is_empty(), "the fleet is full");
}

/// A FOLDER NOBODY SCHEDULED IS REFUSED, which is the whole confinement.
///
/// A scheduled request is confined by its own `dir`, because it has no parent row to sit inside. A
/// job runs as the same user and can write this request directory, so without checking the human's
/// own schedule file, one dropped request would start an agent in ANY existing directory. The
/// review that built this arm reported the gap: "the broker does not check it against the schedules
/// file, so any process of this user that can write the scheduler directory can start a job in any
/// existing folder."
#[test]
fn a_folder_nobody_scheduled_is_refused_and_starts_nothing() {
    let mut b = broker();
    let folder = folder();
    // No `authorise` call: the request names a real directory the human never scheduled.
    publish(&b, Some(folder.path()));

    b.settle();

    assert!(
        scheduled_rows(&b).is_empty(),
        "nothing was started: {}",
        b.app.status
    );
    let error = receipt(&b).and_then(|r| r.error).expect("refused");
    assert_eq!(error.code, ErrorCode::InvalidArgument, "{error:?}");
    assert!(
        error
            .message
            .contains("schedule entry \"entry-1\" is not in the schedule list"),
        "{error:?}"
    );
}

/// AND A DISABLED ENTRY WITHDRAWS THE PERMISSION. Turning an entry off is how a human says "not this
/// folder any more", so a request already on disk must not outlive it.
#[test]
fn a_disabled_entry_no_longer_authorises_its_folder() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    let mut schedules: agent_manager::scheduler::Schedules =
        agent_manager::state::read_json_opt(&scheduler::schedules_path(&b.registry))
            .unwrap()
            .unwrap();
    schedules.entries[0].enabled = false;
    agent_manager::state::write_json_atomic(&scheduler::schedules_path(&b.registry), &schedules)
        .unwrap();
    publish(&b, Some(folder.path()));

    b.settle();

    assert!(
        scheduled_rows(&b).is_empty(),
        "nothing was started: {}",
        b.app.status
    );
    let error = receipt(&b).and_then(|r| r.error).expect("refused");
    assert_eq!(error.code, ErrorCode::InvalidArgument, "{error:?}");
}

/// Rewrite the human's schedule file as `edit` leaves it.
fn edit_schedules(b: &Broker, edit: impl FnOnce(&mut Vec<scheduler::ScheduleEntry>)) {
    let path = scheduler::schedules_path(&b.registry);
    let mut schedules: scheduler::Schedules = agent_manager::state::read_json_opt(&path)
        .unwrap()
        .unwrap_or_default();
    edit(&mut schedules.entries);
    agent_manager::state::write_json_atomic(&path, &schedules).unwrap();
}

fn refused(b: &Broker, why: &str) {
    assert!(b.pane.steps().is_empty(), "launched: {}", b.app.status);
    assert!(scheduled_rows(b).is_empty(), "{}", b.app.status);
    let receipt = receipt(b).expect("answered");
    assert_eq!(receipt.state, ReceiptState::Failed, "{receipt:?}");
    let error = receipt.error.expect("refused");
    assert!(error.message.contains(why), "{error:?}");
}

#[test]
fn a_request_naming_another_enabled_entrys_folder_is_refused() {
    let mut b = broker();
    let (own, other) = (folder(), folder());
    authorise(&b, own.path());
    edit_schedules(&b, |entries| {
        let mut second = entries[0].clone();
        second.id = "entry-2".into();
        second.folder = other.path().to_path_buf();
        entries.push(second);
    });
    publish(&b, Some(other.path()));

    b.settle();

    refused(&b, "is not the folder of schedule entry \"entry-1\"");
}

#[test]
fn a_scheduled_request_for_a_chat_session_is_refused() {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    let request = SpawnRequest {
        schema_version: spawn::SCHEMA_VERSION,
        request_id: REQ.into(),
        parent_session: "entry-1".into(),
        created_at: 1_000,
        args: SpawnArgs {
            dir: Some(folder.path().to_path_buf()),
            kind: LaunchKind::Chat,
            ..args("sweep the logs")
        },
    };
    spawn::publish_request(&requests(&b), &request).unwrap();

    b.settle();

    refused(&b, "a scheduled task runs only as a job");
}

/// Claim and stage, apply `change`, then let the broker try to launch.
fn changed_after_staging(change: impl FnOnce(&mut Broker), why: &str) {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    b.step();
    b.step();
    assert_eq!(scheduled_rows(&b).len(), 1, "staged: {}", b.app.status);
    assert!(b.pane.steps().is_empty());

    change(&mut b);
    b.settle();

    refused(&b, why);
}

#[test]
fn an_entry_disabled_between_staging_and_launch_does_not_launch() {
    changed_after_staging(
        |b| edit_schedules(b, |entries| entries[0].enabled = false),
        "schedule entry \"entry-1\" is disabled",
    );
}

/// The entry id comes back from the request file, so a broker that never saw the stage checks it.
#[test]
fn an_entry_deleted_before_a_restarted_broker_launches_does_not_launch() {
    changed_after_staging(
        |b| {
            edit_schedules(b, Vec::clear);
            b.app.spawn.jobs.clear();
            b.app.spawn.recovered = false;
        },
        "schedule entry \"entry-1\" is not in the schedule list",
    );
}

#[test]
fn an_entry_moved_to_another_folder_after_staging_does_not_launch() {
    let other = folder();
    changed_after_staging(
        |b| edit_schedules(b, |e| e[0].folder = other.path().to_path_buf()),
        "is not the folder of schedule entry",
    );
}

#[test]
fn a_schedule_list_unreadable_at_launch_does_not_launch() {
    changed_after_staging(
        |b| std::fs::write(scheduler::schedules_path(&b.registry), "{").unwrap(),
        "the schedule list could not be read",
    );
}

/// A row an earlier build staged as a chat is still not launched.
#[test]
fn a_scheduled_row_staged_as_a_chat_does_not_launch() {
    changed_after_staging(
        |b| {
            Registry::update(&b.registry, |reg| {
                for launch in reg.projects.iter_mut().filter_map(|p| p.launch.as_mut()) {
                    launch.kind = LaunchKind::Chat;
                }
            })
            .unwrap();
        },
        "a scheduled task runs only as a job",
    );
}

/// AND IT SAYS WHY IT COULD NOT BE READ. The refusal is written into a receipt a person reads hours
/// later, so the reason is the whole value of the line. Measured on a live fleet: five consecutive
/// firings failed with `the schedule list could not be read (parse …/schedules.json)` and nothing
/// else, against a file that WAS valid JSON — the reading process was simply too old to know a
/// field in it, and `{error}` had dropped serde's own sentence. The file here is valid JSON whose
/// shape is wrong, which is exactly that case and which `{error}` alone cannot distinguish from a
/// truncated write.
/// → `docs/decisions.md`, "a refusal that hides its reason is a refusal nobody can act on".
#[test]
fn an_unreadable_schedule_list_says_what_was_wrong_with_it() {
    changed_after_staging(
        |b| {
            std::fs::write(
                scheduler::schedules_path(&b.registry),
                r#"{"entries":[{"id":"entry-1"}]}"#,
            )
            .unwrap();
        },
        "missing field",
    );
}

/// A SUCCESSOR IMAGE RESUMES AT EITHER DURABLE STATE, AND LAUNCHES ONCE.
///
/// This is the in-process half of what a self-refresh does: the broker that comes back is a
/// different image with an empty queue, and whatever the durable receipt says, the job must run
/// exactly once. `pmtui-codex` measured the real thing on merged `12b3cc8` by swapping a private
/// copy of the broker binary — same pid, new inode, one engine invocation, `Done`, zero rows — at
/// `Claimed` and at `Staged` separately. One `step` leaves `Claimed`; two leave `Staged`.
///
/// The binary swap itself cannot be reached from a test runner that would have to replace itself,
/// so this covers the part that is cheap: the resumption, parameterised exactly as codex suggested.
/// → `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
fn a_successor_resumes_and_launches_once(steps_before_the_swap: usize, expected: ReceiptState) {
    let mut b = broker();
    let folder = folder();
    authorise(&b, folder.path());
    publish(&b, Some(folder.path()));
    for _ in 0..steps_before_the_swap {
        b.step();
    }
    // The DURABLE state is the receipt, not the row: a row only exists from `Staged` on, which is
    // itself the difference between the two cases.
    assert_eq!(
        receipt(&b).expect("a receipt exists once claimed").state,
        expected,
        "the swap happens at {expected:?}: {}",
        b.app.status
    );

    // The successor: the same durable state, none of the in-memory queue.
    b.app.spawn.jobs.clear();
    b.app.spawn.recovered = false;
    b.app.refresh();
    b.settle();

    assert_eq!(scheduled_rows(&b).len(), 1, "{}", b.app.status);
    assert_eq!(
        b.pane.steps().len(),
        1,
        "exactly one launch across the handover, not one per image"
    );
}

#[test]
fn a_successor_at_claimed_launches_once() {
    a_successor_resumes_and_launches_once(1, ReceiptState::Claimed);
}

#[test]
fn a_successor_at_staged_launches_once() {
    a_successor_resumes_and_launches_once(2, ReceiptState::Staged);
}
