//! The shared lifecycle core: the file writes, the idempotent case, and which refusals retry.

use agent_manager::registry::{
    Engine, LaunchKind, LaunchRecord, LaunchState, Mode, ProjectEntry, Registry,
};
use agent_manager::state::{ProjectPaths, Tier};

use super::{Done, describe, rename, set_enabled, set_tier};

fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(row("alpha", &root));
    reg.save(&reg_path).unwrap();
    (dir, reg_path, root)
}

/// THE IDEMPOTENT CASE IS A SUCCESS. "It is in the state you asked for" is the outcome the caller
/// wanted; failing on it would make every retry an error.
#[test]
fn asking_for_the_state_it_is_already_in_is_done() {
    let (_d, reg, _root) = fixture();
    assert_eq!(set_enabled(&reg, "alpha", false).unwrap(), Done::Changed);
    assert_eq!(
        set_enabled(&reg, "alpha", false).unwrap(),
        Done::AlreadyThere
    );
    assert_eq!(set_enabled(&reg, "alpha", true).unwrap(), Done::Changed);
}

#[test]
fn pause_writes_the_switch_pmd_reads() {
    let (_d, reg, _root) = fixture();
    set_enabled(&reg, "alpha", false).unwrap();
    assert!(!Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A name goes through the registry's own normaliser, so the CLI cannot store one the dashboard
/// would reject — the drift `message --list` printing a raw `display_name` already caused once.
#[test]
fn a_name_is_normalised_and_an_empty_one_clears_it() {
    let (_d, reg, _root) = fixture();
    rename(&reg, "alpha", "  The Build  ").unwrap();
    assert_eq!(
        Registry::load(&reg).unwrap().projects[0]
            .display_name
            .as_deref(),
        Some("The Build")
    );
    rename(&reg, "alpha", "").unwrap();
    assert_eq!(Registry::load(&reg).unwrap().projects[0].display_name, None);
}

#[test]
fn a_control_character_in_a_name_is_refused_terminally() {
    let (_d, reg, _root) = fixture();
    let r = rename(&reg, "alpha", "bad\u{7}name").expect_err("refused");
    assert!(
        !r.is_retryable(),
        "a bad name never becomes good by retrying"
    );
}

/// A MISSING `config.json` is a session whose dial was never touched — which is every fresh row.
/// It must be created, not reported as an error; that cost the first live `--tier` an exit 1.
#[test]
fn the_tier_creates_a_config_that_does_not_exist_yet() {
    let (_d, reg, root) = fixture();
    let config = ProjectPaths::for_session(&root, "alpha").config();
    assert!(!config.exists());
    assert_eq!(
        set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap(),
        Done::Changed
    );
    assert!(config.exists());
    assert_eq!(
        set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap(),
        Done::AlreadyThere
    );
    assert_eq!(
        set_tier(&root, &reg, "alpha", Tier::Standard).unwrap(),
        Done::Changed
    );
}

/// A PRESENT-but-corrupt config still refuses: overwriting it would silently reset the human's
/// dial, which is the opposite of the defaulting that protects a MISSING one.
#[test]
fn a_corrupt_config_is_refused_rather_than_reset() {
    let (_d, reg, root) = fixture();
    let config = ProjectPaths::for_session(&root, "alpha").config();
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "{not json").unwrap();
    let r = set_tier(&root, &reg, "alpha", Tier::Autopilot).expect_err("refused");
    assert!(!r.is_retryable());
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "{not json");
}

#[test]
fn an_unknown_id_is_terminal_not_retryable() {
    let (_d, reg, _root) = fixture();
    let r = set_enabled(&reg, "nope", false).expect_err("refused");
    assert!(!r.is_retryable(), "polling will not make the row appear");
    assert!(r.message().contains("nope"));
}

/// A JOB is not a session: it reports a result and exits, so it will never accept a lifecycle
/// change and a retryable answer would invite a caller to poll forever.
#[test]
fn a_job_row_is_refused_terminally() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    let mut job = row("kid", &root);
    job.spawned_by = Some("parent".into());
    // `is_job` reads the LAUNCH kind, not a flag on the row.
    job.launch = Some(LaunchRecord {
        server: None,
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    reg.projects.push(job);
    reg.save(&reg_path).unwrap();

    let r = set_enabled(&reg_path, "kid", false).expect_err("refused");
    assert!(!r.is_retryable());
    assert!(r.message().contains("job"), "{}", r.message());
}

/// ONE vocabulary for both surfaces: the status line and the JSON `detail` are the same words.
#[test]
fn the_wording_is_shared() {
    assert_eq!(describe("a", "paused", &Done::Changed), "a: paused");
    assert_eq!(
        describe("a", "paused", &Done::AlreadyThere),
        "a was already paused"
    );
}

/// A plain Standard row, the shape every test here starts from.
fn row(id: &str, root: &std::path::Path) -> ProjectEntry {
    ProjectEntry {
        instance_id: None,
        id: id.into(),
        display_name: None,
        root: root.to_path_buf(),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    }
}

/// Resume is the same switch the other way, and the registry is the only thing it touches.
#[test]
fn resume_sets_the_switch_back() {
    let (_d, reg, _root) = fixture();
    set_enabled(&reg, "alpha", false).unwrap();
    assert_eq!(set_enabled(&reg, "alpha", true).unwrap(), Done::Changed);
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A CORRUPT registry is terminal for every verb, and is never replaced with an empty one.
#[test]
fn a_corrupt_registry_refuses_every_verb() {
    let dir = tempfile::tempdir().unwrap();
    let reg = dir.path().join("registry.json");
    std::fs::write(&reg, "{not json").unwrap();
    for r in [
        set_enabled(&reg, "alpha", false),
        rename(&reg, "alpha", "x"),
    ] {
        let r = r.expect_err("refused");
        assert!(!r.is_retryable());
        assert!(r.message().contains("could not read"), "{}", r.message());
    }
    assert_eq!(std::fs::read_to_string(&reg).unwrap(), "{not json");
}

/// A CONTENDED write lease is the RETRYABLE family, and nothing is written. This is the split the
/// exit-code contract rests on, so it is asserted against a really-held lock rather than mocked.
#[test]
fn a_contended_lease_is_retryable_and_writes_nothing() {
    let (_d, reg, _root) = fixture();
    let lock = agent_manager::lease::write_lock_path(&reg);
    let held =
        agent_manager::lease::acquire_with_retry(&lock, 5, std::time::Duration::from_millis(5))
            .expect("lockable")
            .expect("free");

    let r = set_enabled(&reg, "alpha", false).expect_err("refused while held");
    assert!(r.is_retryable(), "contention is ask-again, not give-up");
    assert!(
        Registry::load(&reg).unwrap().projects[0].enabled,
        "nothing was written"
    );

    drop(held);
    assert_eq!(set_enabled(&reg, "alpha", false).unwrap(), Done::Changed);
}

/// A REMOVAL WHOSE WRITE LOCK CANNOT BE CREATED KILLS NOTHING AND DELETES NOTHING.
///
/// `Registry::lease` hands back an UNLOCKED lease in that case, deliberately, so an ordinary
/// mutation still works on a read-only mount (`docs/decisions.md`, "Every registry mutation takes a
/// write lease"). A removal is not an ordinary mutation: its scope deletes a resume marker, a
/// worktree and a state subtree, and the launch re-check in the final write is a belt for the ROW
/// alone. A directory at the lock path is how this forces the open to fail — `try_acquire` opens it
/// for writing, which is `EISDIR`.
#[test]
fn a_removal_refuses_an_unlocked_lease_rather_than_deleting_unserialised() {
    let (_d, reg, root) = fixture();
    std::fs::create_dir_all(agent_manager::lease::write_lock_path(&reg)).unwrap();
    let marker = ProjectPaths::new(&root).session();
    std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
    std::fs::write(&marker, "resume-me").unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> idle");

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(why.is_retryable(), "the next attempt opens the lock again");
    assert!(
        why.message().contains("write lock could not be created"),
        "{}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "{:?}", pane.terminated());
    assert!(marker.exists(), "and the resume marker is left alone");
    assert_eq!(Registry::load(&reg).unwrap().projects.len(), 1);
}

/// THE RULE THE LEASED RE-READ ENFORCES. A hint that saw no job took no broker lease; if the truth
/// under the lease is a job, the removal stops before any kill, because a job is ended under the
/// broker lease and reaching for it here would invert the lock order.
#[test]
fn a_job_the_hint_missed_stops_a_take_and_never_a_held() {
    use super::{Broker, a_job_the_hint_missed};

    let stopped = a_job_the_hint_missed(Broker::Take, false, true, "kid")
        .expect("the hint missed a job and nothing holds the broker lease");
    assert!(stopped.is_retryable(), "the next attempt hints correctly");
    // IT SAYS NOTHING WAS KILLED, because nothing was: this returns before the kill. A removal that
    // refuses after killing is the mistake the fence exists to stop.
    assert!(
        stopped.message().contains("became a job")
            && stopped
                .message()
                .contains("Nothing was killed and nothing was deleted"),
        "{}",
        stopped.message()
    );

    for (why, broker, held, is_job) in [
        (
            "the lease is in hand, which is the ordinary job removal",
            Broker::Take,
            true,
            true,
        ),
        (
            "an ordinary session needs no broker lease",
            Broker::Take,
            false,
            false,
        ),
        (
            "Held means the CALLER holds it, so no lease of our own is expected",
            Broker::Held,
            false,
            true,
        ),
    ] {
        assert!(
            a_job_the_hint_missed(broker, held, is_job, "kid").is_none(),
            "{why}"
        );
    }
}

/// A rename on a MISSING row is terminal, and the normaliser's trimming is what is stored.
#[test]
fn rename_refuses_a_missing_row() {
    let (_d, reg, _root) = fixture();
    let r = rename(&reg, "ghost", "X").expect_err("refused");
    assert!(!r.is_retryable());
}

/// The cadence is CLAMPED by the shared `apply_cadence_edit`, not by a second copy of the bounds
/// here — a value under the floor comes back as the floor, and asking for it twice is idempotent.
#[test]
fn the_cadence_is_clamped_once_and_is_idempotent() {
    let (_d, reg, root) = fixture();
    assert_eq!(
        super::set_cadence(&root, &reg, "alpha", 1).unwrap(),
        Done::Changed
    );
    let control = ProjectPaths::for_session(&root, "alpha").control();
    let stored = agent_manager::state::read_json::<agent_manager::state::Control>(&control)
        .unwrap()
        .human_cadence_s
        .unwrap();
    assert!(
        stored >= agent_manager::job_engine::CADENCE_MIN_S,
        "clamped up to the floor, got {stored}"
    );
    assert_eq!(
        super::set_cadence(&root, &reg, "alpha", stored).unwrap(),
        Done::AlreadyThere
    );
}

// ---- the Driver-taking verbs, through the bin's own fake pane --------------------------

use super::{Removed, send_message};
use crate::tests::FakePane;

/// `remove` WITH NO OPERATOR VOUCH, which is every call below but the ones that test one — and the
/// shape the dashboard's `d` always calls, because a keypress asserts nothing about where a child
/// is. The tests that pass `--launched-on` call `super::remove` directly, so a vouch is visible in
/// the test that depends on it rather than threaded through seventeen that do not.
fn remove(
    reg: &std::path::Path,
    id: &str,
    session: &str,
    driver: &dyn agent_manager::tmux::Driver,
) -> Result<Removed, super::Refusal> {
    super::remove(reg, id, session, driver, None, None, super::Broker::Take)
}

/// REMOVE ends the terminal, drops the row, and leaves a sibling alone.
#[test]
fn remove_ends_the_terminal_and_drops_only_its_own_row() {
    let (_d, reg, root) = fixture();
    // A sibling at the same root, which must survive.
    Registry::update(&reg, |r| r.projects.push(row("keepme", &root))).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> idle");

    let done: Removed = remove(&reg, "alpha", &session, &pane).expect("removed");
    assert!(done.warnings.is_empty(), "{:?}", done.warnings);
    assert!(!done.state_kept);
    assert_eq!(pane.terminated(), vec![session], "the pane was ended");
    let left: Vec<String> = Registry::load(&reg)
        .unwrap()
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(left, vec!["keepme".to_string()]);
}

/// A ROW ON ANOTHER TMUX SERVER IS REFUSED, BEFORE ANYTHING IS KILLED OR WRITTEN.
///
/// A tmux session is named from the row's id and root alone, so the SAME NAME exists on every
/// server. `pmtui-codex` ran this over two real servers: with the authoritative row naming A and an
/// unrelated namesake on B, `session --remove --yes` on B returned 0 "removed", killed B's
/// namesake, dropped the row and answered the parent `cancelled`, while the intended child kept
/// running on A. Nothing about that is recoverable, so the refusal comes first.
/// → `docs/decisions.md`, "a removal that cannot reach the child must refuse, not guess".
#[test]
fn remove_refuses_a_row_whose_launch_names_another_server() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Chat,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: Some("am-elsewhere".into()),
            });
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    // A LIVE NAMESAKE HERE, which is the thing that must not be killed.
    let pane = FakePane::live(&session, "> something else entirely").on_socket("pm-here");

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(!why.is_retryable(), "retrying on this server cannot help");
    assert!(
        why.message().contains("am-elsewhere") && why.message().contains("pm-here"),
        "the refusal names both servers: {}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "the namesake on this server is untouched: {:?}",
        pane.terminated()
    );
    let left: Vec<String> = Registry::load(&reg)
        .unwrap()
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(
        left,
        vec!["alpha".to_string()],
        "and the row is still there"
    );
}

/// ABSENT EVIDENCE REFUSES, for a row whose launch got past `pending`. An earlier version of this
/// dropped the row and spared only the terminal, on the argument that refusing leaves a row nobody
/// can clear. `pmtui-codex` ran that against real tmux with a live job in its own clean worktree:
/// removal is NOT a row-only operation, so it published `cancelled` naming this server, pruned the
/// running child's checkout and purged its output, while both panes survived. A row nobody can
/// remove is recoverable. A deleted checkout is not.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn remove_refuses_a_launched_row_that_records_no_server() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Chat,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: None,
            });
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> something else entirely").on_socket("pm-here");

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(!why.is_retryable());
    assert!(
        why.message().contains("nothing records which tmux server"),
        "{}",
        why.message()
    );
    // THE ID LEADS, so `lead_with_name` can swap the display name in and so the first 80 columns
    // of `self.status` carry the verdict. The previous wording put the id mid-sentence, which
    // defeated both.
    assert!(
        why.message().starts_with("alpha was not changed:"),
        "the refusal must lead with the id: {}",
        why.message()
    );
    // EVERY LOSS IT WOULD CAUSE IS NAMED. An audit found the old sentence claimed the checkout
    // unconditionally — `prune` refuses a DIRTY one, pinned by
    // `removing_a_job_with_uncommitted_work_keeps_its_worktree_and_state` — and never mentioned
    // the log and state purge or the `cancelled` receipt, which is job-terminal and so permanent.
    // THIS FIXTURE HAS NO WORKTREE (`branch: None`, `base_commit: None`), which is exactly why the
    // checkout half of the old message was asserted nowhere in the tree.
    for loss in [
        "could end an unrelated terminal",
        "delete its log, state and any clean checkout",
        "answer its parent as cancelled here",
    ] {
        assert!(
            why.message().contains(loss),
            "the refusal must name {loss:?}: {}",
            why.message()
        );
    }
    assert!(
        pane.terminated().is_empty(),
        "nothing is killed on a guess: {:?}",
        pane.terminated()
    );
    assert!(
        Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "alpha"),
        "and the row stays, because clearing it would purge this session's log and state, answer \
         its parent as cancelled on the wrong server, and delete a clean checkout still in use"
    );
}

// ---- the row nothing could place, and the person who places it -----------------------------

/// A launched row whose records name NO server: `socket` and `server` both absent, which only a
/// build from before `LaunchRecord.socket` wrote. It is the one row the refusal above leaves with
/// no way out at all, because the harvest will not retire it for the same reason.
fn unplaceable(
    socket: Option<&str>,
) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let (dir, reg, root) = fixture();
    let socket = socket.map(str::to_string);
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Job,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: socket.clone(),
            });
        }
    })
    .unwrap();
    (dir, reg, root)
}

/// THE DEAD END HAS AN EXIT, and it is a person's own answer. The records name no server, so the
/// product may not guess one — but a person can read their own tmux servers, and `--launched-on`
/// is them saying which. The removal that follows is the ORDINARY one: it runs against the server
/// they named, which is the server the kill goes to and the server the receipt records.
/// → `docs/decisions.md`, "a person may name the server a record never did".
#[test]
fn a_person_who_names_the_server_can_clear_a_row_nothing_could_place() {
    let (_d, reg, root) = unplaceable(None);
    let session = agent_manager::tmux::session_name("alpha", &root);
    // The fake drives `pm-test`, which is the server being named.
    let pane = FakePane::live(&session, "> whatever is left of it");

    super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("pm-test"),
        None,
        super::Broker::Take,
    )
    .expect("cleared");

    assert_eq!(
        pane.terminated(),
        vec![session],
        "the terminal on the named server was ended"
    );
    assert!(
        !Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "alpha"),
        "and the row is gone, which nothing could achieve before"
    );
}

/// A VOUCH IS NOT A LICENCE TO KILL HERE. Naming a server this pmtui is not on takes the SAME
/// refusal a recorded endpoint elsewhere takes — so a person who answers from the wrong dashboard
/// is told which pmtui to run it from, rather than having the namesake on this one killed and this
/// session's files deleted. That namesake is the loss the refusal exists for.
#[test]
fn a_vouch_for_another_server_refuses_here_and_kills_nothing() {
    let (_d, reg, root) = unplaceable(None);
    let session = agent_manager::tmux::session_name("alpha", &root);
    // A LIVE NAMESAKE on this server, which is the thing that must not be killed.
    let pane = FakePane::live(&session, "> something else entirely").on_socket("pm-here");

    let why = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("am-elsewhere"),
        None,
        super::Broker::Take,
    )
    .expect_err("refused: not this server");

    assert!(!why.is_retryable(), "{}", why.message());
    assert!(
        why.message().contains("am-elsewhere") && why.message().contains("pm-here"),
        "the refusal names both servers: {}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "the namesake on this server is untouched: {:?}",
        pane.terminated()
    );
    assert!(
        Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "alpha"),
        "and the row stays"
    );
}

/// IT ANSWERS A SILENCE, NEVER A RECORD. A row that records where it ran is placed by that record,
/// and a person's claim does not move it: `endpoint_of`'s rule is that the row's own record wins
/// from `Attempted` onward, and a flag that could overrule it would hand the dashboard back the
/// power to kill a namesake on the wrong server — this time with a person's name on it.
#[test]
fn a_vouch_never_overrules_the_server_a_row_records() {
    let (_d, reg, root) = unplaceable(Some("am-elsewhere"));
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> something else entirely").on_socket("pm-here");

    let why = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("pm-here"),
        None,
        super::Broker::Take,
    )
    .expect_err("the record decides, so this is still elsewhere");

    assert!(
        why.message().contains("runs on tmux server am-elsewhere"),
        "the recorded server is the one named: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "and nothing was killed");
}

/// AND THE NAMED SOCKET IS STILL IDENTITY-CHECKED. Placing a row by a person's word does not skip
/// `attest`: a row that recorded WHICH SERVER PROCESS it launched on, and whose socket is absent,
/// gets the named socket probed and the answer compared, so a replacement server at that address
/// is refused exactly as a recorded one would be.
/// → `docs/decisions.md`, "a kill on a stranger is not a kill".
#[test]
fn a_vouched_socket_answered_by_a_stranger_is_still_refused() {
    let (_d, reg, root) = unplaceable(None);
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            if let Some(launch) = entry.launch.as_mut() {
                launch.server = Some("fake:1".into());
            }
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working").on_server("stranger:2");

    let why = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("pm-test"),
        None,
        super::Broker::Take,
    )
    .expect_err("a stranger answered the named socket");

    assert!(
        why.message().contains("stranger:2"),
        "and names who answered: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "and nothing was killed");
}

/// A ROW WITH NO LAUNCH AT ALL IS A PERSON'S OWN SESSION, which lives on the server its dashboard
/// runs on. The refusal above must not reach it, or `d` would stop working for ordinary sessions.
#[test]
fn remove_proceeds_for_a_row_that_was_never_launched_by_a_broker() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> idle").on_socket("pm-here");

    remove(&reg, "alpha", &session, &pane).expect("removed");

    assert_eq!(pane.terminated(), vec![session]);
}

/// RETIREMENT KILLS NOTHING. The harvest proved the exit at the row's own endpoint and wrote the
/// answer already; a second kill from here would be aimed at a name on whatever server this process
/// happens to be, and a refusal would leave the finished row enabled for ever.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn retire_drops_the_row_without_touching_any_terminal() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        r.projects.push(row("keepme", &root));
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Job,
                branch: None,
                base_commit: None,
                land_target: None,
                // Another server entirely. Retirement does not care: it kills nothing.
                socket: Some("am-elsewhere".into()),
            });
        }
    })
    .unwrap();

    let done = super::retire(&reg, "alpha", "r1").expect("retired");

    assert!(done.warnings.is_empty(), "{:?}", done.warnings);
    let left: Vec<String> = Registry::load(&reg)
        .unwrap()
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(left, vec!["keepme".to_string()], "the row is gone");
}

/// THE IDENTITY GATE FAILS CLOSED, and runs before ANY file is touched AND before the final
/// receipt is published. It stands between a caller and a working checkout, so "the list could not
/// be read" must stop it rather than wave it through — the first version returned "unchanged" for
/// an unreadable list AND for a row that had already left, sat after the resume marker and the chat
/// lock were deleted, and then still sat after the manual path's `cancelled` receipt.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn a_cleanup_whose_launch_no_longer_matches_writes_and_deletes_nothing() {
    let (_d, reg, root) = with_child(LaunchKind::Job);
    // The resume marker, which `drop_row` deletes — and which belongs to whatever session holds
    // this id NOW, so a mismatched identity must leave it where it is.
    let marker = agent_manager::state::ProjectPaths::new(&root).session();
    std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
    std::fs::write(&marker, "a conversation id").unwrap();

    // `retire`'s own front gate, which refuses before it even calls the cleanup.
    let why = super::retire(&reg, "kid", OTHER_REQ_ID).expect_err("refused");
    assert!(!why.is_retryable(), "a different launch is not a retry");

    // AND THE GATE INSIDE THE CLEANUP, which covers the window between the two — reached directly,
    // because from outside it can only be hit by winning a real race. The row in hand still names
    // the original request; the registry on disk has moved on.
    let snapshot = Registry::load(&reg).unwrap();
    let row = snapshot
        .projects
        .iter()
        .find(|p| p.id == "kid")
        .unwrap()
        .clone();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "kid") {
            entry.launch.as_mut().unwrap().request_id = OTHER_REQ_ID.into();
        }
    })
    .unwrap();

    for (what, answer, by_a_person) in [
        ("automatic retirement", None, false),
        // THE MANUAL FORM WRITES A FINAL RECEIPT FIRST, so a test that only passes `None` cannot
        // see that ordering — which is how the write came to sit above the gate.
        ("a person's removal", Some("pm-test"), true),
    ] {
        let lease = Registry::lease(&reg).expect("the lease is free in this test");
        let why = super::drop_row(&reg, &snapshot, &row, "kid", answer, by_a_person, lease)
            .expect_err("refused");
        assert!(
            why.message().contains("no longer the session"),
            "{what}: {}",
            why.message()
        );
        assert!(marker.exists(), "{what}: the resume marker is left alone");
        assert!(
            spawn::read_receipt(&requests_dir(&root), REQ_ID)
                .expect("readable")
                .is_none(),
            "{what}: and no final answer is published for a session this is not deciding about"
        );
        assert!(
            Registry::load(&reg)
                .unwrap()
                .projects
                .iter()
                .any(|p| p.id == "kid"),
            "{what}: nor is its row dropped"
        );
    }
}

/// THE FILES A ROW NAMES ARE DELETED UNDER ITS LEASE, so a session re-created at the same id and
/// root while a cleanup runs keeps its state.
///
/// THE RENDEZVOUS IS THE LEASE ITSELF, which is what makes this a proof rather than a race: the
/// re-creation takes the write lease FIRST, so the retirement cannot reach its own leased recheck
/// until the new launch is on disk. Before the fix the recheck and the deletions needed no lease, so
/// the purge ran here — inside the 150ms below — and cleared the state of the session that now holds
/// the id, with only the final `retain` ever waiting.
/// → `docs/decisions.md`, "the files a row names are deleted under its lease".
#[test]
fn a_cleanup_cannot_clear_a_session_re_created_while_it_ran() {
    let (_d, reg, root) = with_child(LaunchKind::Job);
    // The state subtree, which is addressed by (root, id) alone and so belongs to whichever launch
    // holds the id NOW.
    let state = ProjectPaths::for_session(&root, "kid").state_dir();
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("state.json"), "{}").unwrap();

    let lease = Registry::lease(&reg).expect("the lease is free");
    let retiring = {
        let reg = reg.clone();
        std::thread::spawn(move || super::retire(&reg, "kid", REQ_ID))
    };
    std::thread::sleep(std::time::Duration::from_millis(150));
    lease
        .update(|r| {
            for entry in r.projects.iter_mut().filter(|entry| entry.id == "kid") {
                entry.launch.as_mut().unwrap().request_id = OTHER_REQ_ID.into();
            }
        })
        .unwrap();

    let outcome = retiring.join().unwrap();
    assert!(
        state.join("state.json").exists(),
        "the re-created session's state is left alone"
    );
    // EITHER IDENTITY GATE IS A CORRECT ANSWER: the leased recheck ("no longer the session this was
    // deciding about") is the one this exercises, and `retire`'s own front gate ("no longer the
    // launch that finished") is what answers if the re-creation beats even its first read.
    let why = outcome.expect_err("refused");
    assert!(why.message().contains("no longer the"), "{}", why.message());
}

/// AN AUTOMATIC RETIREMENT WHOSE WORKTREE WILL NOT PRUNE KEEPS THE ROW, AND SAYS SO.
///
/// Keeping the row was the fix for a contradiction `pmtui-codex` read off the source. It then
/// measured the half I had missed: `drop_row` returned `Ok` for the kept row, the caller read every
/// `Ok` as a removal, and the dashboard logged "retired · done" and "finished clearing" about a row
/// still on screen — and threw away its drafts. `row_kept` is how the caller can tell.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn an_automatic_retirement_that_cannot_prune_keeps_the_row_and_reports_it() {
    let (_d, reg, root) = with_child(LaunchKind::Job);
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "kid") {
            let launch = entry.launch.as_mut().unwrap();
            launch.branch = Some("pm/kid".into());
            launch.base_commit = Some("abc1234".into());
        }
    })
    .unwrap();
    // The worktree DIRECTORY exists but `root` is not a repository, so the prune fails.
    std::fs::create_dir_all(
        agent_manager::state::ProjectPaths::for_session(&root, "kid")
            .state_dir()
            .join("worktree"),
    )
    .unwrap();

    let done = super::retire(&reg, "kid", REQ_ID).expect("no refusal: the answer is already out");

    assert!(done.state_kept, "its state is kept with the worktree");
    assert!(
        done.row_kept,
        "AND the caller is told the row is still listed: {:?}",
        done.warnings
    );
    assert!(
        Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "kid"),
        "which it is, because a row is the only thing on screen pointing at work left behind"
    );
}

/// THE SAME SERVER IS NOT ANOTHER SERVER. The refusal above must not block the ordinary removal of
/// a row this pmtui launched itself.
#[test]
fn remove_proceeds_when_the_row_names_this_server() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Chat,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: Some("pm-here".into()),
            });
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> idle").on_socket("pm-here");

    remove(&reg, "alpha", &session, &pane).expect("removed");

    assert_eq!(pane.terminated(), vec![session], "the pane was ended");
}

/// THE TERMINAL IS ENDED EVEN FOR A ROW ALREADY GONE. A registry rewritten under us can leave a
/// live pane that only `d` would ever reap, so the kill happens before the row lookup.
#[test]
fn remove_reaps_a_terminal_whose_row_has_already_left() {
    let (_d, reg, _root) = fixture();
    let pane = FakePane::live("pm-ghost-1", "> idle");
    let why = remove(&reg, "ghost", "pm-ghost-1", &pane).expect_err("no such row");
    assert!(!why.is_retryable());
    assert_eq!(pane.terminated(), vec!["pm-ghost-1".to_string()]);
}

/// A KILL THAT FAILED STOPS THE REMOVAL, and nothing downstream of it runs. The result of
/// `terminate` used to be discarded with `let _ =`, so a genuine failure — a denied kill, tmux not
/// on PATH — read exactly like an already-gone session: the agent kept running while the removal
/// published a final `cancelled` to its parent, purged the state subtree and pruned a clean
/// checkout. Idempotence is not at risk here, because `session_already_gone` keeps every "nothing
/// was there" wording on the `Ok` side; only a real failure reaches the refusal.
/// → `docs/review-backlog.md`, "a kill that never reached a server reports success".
#[test]
fn remove_refuses_when_the_terminal_cannot_be_stopped() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working").failing_terminate();

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    // TERMINAL, NOT RETRYABLE: `Retryable` means a contended write lease, and a denied kill does
    // not clear by asking again.
    assert!(!why.is_retryable(), "{}", why.message());
    assert!(
        why.message().starts_with("alpha was not changed:"),
        "the refusal leads with the id, so `lead_with_name` can swap the display name in and the \
         verdict survives the status line's truncation: {}",
        why.message()
    );
    assert!(
        why.message().contains("its terminal could not be stopped"),
        "{}",
        why.message()
    );
    // AND THE ROW IS STILL THERE, which is the whole point: the agent is running, so its registry
    // row, its state and its checkout are the only record that it exists.
    assert!(
        Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "alpha"),
        "the row must survive a failed kill, or a live agent loses its only record"
    );
}

/// AND A KILL NOBODY ANSWERED IS NOT A KILL. This is the case `pmtui-codex` REPRODUCED against
/// `aedc818`: with the guard on `Err` already in place, it moved a live child's private socket
/// PATHNAME — no replacement server — verified the pane was still alive, and `session --remove
/// --yes` returned 0, "removed", taking the checkout and the row with it. `error connecting to` is
/// normalized to a SUCCESS so that an idempotent restart on a host whose tmux is down does not fail,
/// and that success walked straight past the `Err` guard.
///
/// SO THE REFUSAL KEYS ON WHAT WAS PROVED, not on whether an error came back. The pane here is left
/// ALIVE on purpose; that is the whole point of the reproduction.
/// → `docs/decisions.md`, "a kill nobody answered is not a kill".
#[test]
fn remove_refuses_when_no_server_answered_the_kill() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working").unanswered();

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(!why.is_retryable(), "{}", why.message());
    assert!(
        why.message().starts_with("alpha was not changed:"),
        "the refusal leads with the id: {}",
        why.message()
    );
    // THE MESSAGE DOES NOT CLAIM MORE THAN THE VARIANT PROVES. An earlier wording asserted "no tmux
    // server answered at its address" for every unsettled outcome — but `Unconfirmed` is also
    // returned for an absence that names no target, where a server DID answer. An independent attack
    // on the classification caught that, and the assertion below is what keeps it from coming back.
    assert!(
        why.message()
            .contains("nothing proved its terminal was killed"),
        "and says which of the two refusals this is: {}",
        why.message()
    );
    assert!(
        !why.message().contains("no tmux server answered"),
        "without asserting something this variant does not establish: {}",
        why.message()
    );
    // THE KILL WAS ATTEMPTED. Refusing is not the same as not trying: `d` is the only thing that
    // would ever reap that pane, so the attempt must still happen before the outcome is judged.
    assert_eq!(pane.terminated(), vec![session], "the kill was attempted");
    assert!(
        Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "alpha"),
        "and the row survives, because the agent behind that address may still be running"
    );
}

/// A corrupt registry refuses the removal, and the row is not dropped.
#[test]
fn remove_refuses_a_corrupt_registry() {
    let dir = tempfile::tempdir().unwrap();
    let reg = dir.path().join("registry.json");
    std::fs::write(&reg, "{not json").unwrap();
    let pane = FakePane::default();
    let why = remove(&reg, "alpha", "pm-alpha-1", &pane).expect_err("refused");
    assert!(!why.is_retryable());
    assert_eq!(std::fs::read_to_string(&reg).unwrap(), "{not json");
}

/// A MESSAGE goes through the pane gate and is written.
#[test]
fn send_message_writes_through_the_gate() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> ");
    assert_eq!(
        send_message(&reg, "alpha", "ship it", None, &pane).unwrap(),
        Done::Changed
    );
}

/// AN ATTACHED HUMAN REFUSES, and retryably — they may detach.
#[test]
fn send_message_refuses_while_a_human_is_attached() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live_attached(&session, "> ");
    let why = send_message(&reg, "alpha", "ship it", None, &pane).expect_err("refused");
    assert!(why.is_retryable(), "a human can detach: {}", why.message());
}

/// An unknown id is terminal for the send too, and nothing is typed anywhere.
#[test]
fn send_message_refuses_an_unknown_id() {
    let (_d, reg, _root) = fixture();
    let pane = FakePane::default();
    let why = send_message(&reg, "ghost", "hi", None, &pane).expect_err("refused");
    assert!(!why.is_retryable());
}

/// A job row is not messageable, for the reason `message --to <job-id>` answers 1.
#[test]
fn send_message_refuses_a_job_row() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg = dir.path().join("registry.json");
    let mut r = Registry::default();
    let mut job = row("kid", &root);
    job.launch = Some(LaunchRecord {
        server: None,
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    r.projects.push(job);
    r.save(&reg).unwrap();
    let pane = FakePane::default();
    let why = send_message(&reg, "kid", "hi", None, &pane).expect_err("refused");
    assert!(!why.is_retryable());
    assert!(why.message().contains("job"), "{}", why.message());
}

// ---- the parent's receipt, written while the row still exists to describe it ------------

use agent_manager::spawn::{self, ReceiptState};

/// A spawn request id must be a lowercase UUID, which `write_receipt` enforces.
const REQ_ID: &str = "11111111-2222-3333-4444-555555555555";
/// The launch a later session at the same id carries: what the identity gates must tell from
/// [`REQ_ID`].
const OTHER_REQ_ID: &str = "550e8400-e29b-41d4-a716-446655440001";

/// A registry holding a parent and its spawned `kind` child, plus the child's launch record.
fn with_child(kind: LaunchKind) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(row("mum", &root));
    let mut kid = row("kid", &root);
    kid.spawned_by = Some("mum".into());
    kid.launch = Some(LaunchRecord {
        server: None,
        request_id: REQ_ID.into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind,
        branch: None,
        base_commit: None,
        land_target: None,
        // THE SERVER THE FAKE REPORTS, which is what a row this build launched records. A row
        // recording none is the legacy case and has its own test.
        socket: Some("pm-test".into()),
    });
    reg.projects.push(kid);
    reg.save(&reg_path).unwrap();
    // The parent's request directory exists because the parent asked for the child through it.
    std::fs::create_dir_all(requests_dir(&root)).unwrap();
    (dir, reg_path, root)
}

/// Where the parent reads its children's answers.
fn requests_dir(root: &std::path::Path) -> std::path::PathBuf {
    spawn::requests_dir(&ProjectPaths::for_session(root, "mum").state_dir())
}

/// NEITHER CHECK RAN, SO THE REMOVAL REFUSES. The gap `pmtui-codex` found once a socket-less driver
/// stopped returning early: a row that NAMES a server but records no identity got an unbound kill
/// having passed nothing — not the address comparison, which needs this process's own socket, and
/// not an identity proof, which needs a record. One of the two must happen before anything is
/// killed. A chat child records no identity by design, which is why this is not unconditional: its
/// removal still compares addresses, because the real CLI always knows its own socket.
/// → `docs/decisions.md`, "a driver with no socket still has an identity to prove".
#[test]
fn a_named_endpoint_with_no_comparison_and_no_identity_is_refused() {
    let (_d, reg, root) = unplaceable(Some("pm-test"));
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> a live agent").socket_unknown();

    let why = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        None,
        None,
        super::Broker::Take,
    )
    .expect_err("nothing could compare the address or prove the identity");

    assert!(!why.is_retryable());
    assert!(
        why.message().contains("pm-test") && why.message().contains("could land anywhere"),
        "it names the server it could not verify: {}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "and nothing was killed: {:?}",
        pane.terminated()
    );
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "the row stays"
    );
}

/// THE OTHER HALF OF THE RECEIPT RULE, and the half the two-read version could have broken: a
/// receipt that READS FINE and names ANOTHER server must beat a vouch. `pmtui-codex` traced the
/// hole — a valid foreign receipt on read one, an I/O error on read two, and the local vouch was
/// admitted over a record naming somewhere else. One read cannot produce that pair, and this pins
/// the outcome it was producing wrongly.
/// → `docs/decisions.md`, "a receipt nobody could read names no server".
#[test]
fn a_readable_receipt_naming_another_server_beats_a_vouch() {
    let (_d, reg, root) = with_child(LaunchKind::Job);
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|e| e.id == "kid") {
            if let Some(launch) = entry.launch.as_mut() {
                launch.socket = None;
            }
        }
    })
    .unwrap();
    let dir = requests_dir(&root);
    let receipt = spawn::SpawnReceipt {
        schema_version: spawn::RECEIPT_SCHEMA_VERSION,
        request_id: REQ_ID.into(),
        state: ReceiptState::Ready,
        claimed_by: None,
        session: Some(spawn::ReceiptSession {
            server: crate::tests::FAKE_SERVER.into(),
            id: "kid".into(),
            title: None,
            display_name: None,
            root: root.clone(),
            agent: Engine::Claude,
            model: None,
            spawned_by: "mum".into(),
            tmux_session: agent_manager::tmux::session_name("kid", &root),
            state_dir: ProjectPaths::for_session(&root, "kid").state_dir(),
            // THE SERVER THE RECEIPT NAMES, and it is not the one the vouch below names.
            socket: "am-far-away".into(),
        }),
        launch_state: Some(LaunchState::Started),
        error: None,
        next_action: None,
        kind: LaunchKind::Job,
        args_hash: Some("h".into()),
        result: None,
        work: None,
        updated_at: 1,
    };
    spawn::write_receipt(&dir, &receipt).unwrap();

    let session = pane_name(&reg, "kid");
    let pane = FakePane::live(&session, "> a live child").on_socket("pm-here");
    let why = super::remove(
        &reg,
        "kid",
        &session,
        &pane,
        Some("pm-here"),
        None,
        super::Broker::Take,
    )
    .expect_err("a readable record names the server, so no vouch applies");

    assert!(
        why.message().contains("am-far-away"),
        "the refusal names the server the RECEIPT recorded, not the vouched one: {}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "nothing killed: {:?}",
        pane.terminated()
    );
}

/// FINDING 3 FROM `pmtui-codex`: a lookup that FAILED is not a lookup that found nothing.
/// `endpoint_of` erases a receipt read error with `.ok().flatten()`, which was harmless while
/// `Unknown` meant only "refuse" — and stopped being harmless once `--launched-on` made `Unknown`
/// also mean "a person may name the server". If the unreadable receipt would have named a DIFFERENT
/// server, honouring the vouch removes against the person's own while the real child keeps running.
/// So the read failure refuses, and the message does NOT invite a vouch it would not honour.
#[test]
fn an_unreadable_receipt_refuses_rather_than_accepting_a_vouch() {
    let (_d, reg, root) = with_child(LaunchKind::Job);
    // The row must name no server of its own, or the receipt is never consulted.
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|e| e.id == "kid") {
            if let Some(launch) = entry.launch.as_mut() {
                launch.socket = None;
            }
        }
    })
    .unwrap();
    let dir = requests_dir(&root);
    std::fs::write(
        agent_manager::spawn::receipt_path(&dir, REQ_ID),
        "{not json",
    )
    .unwrap();

    let session = pane_name(&reg, "kid");
    let pane = FakePane::live(&session, "> a live child").on_socket("pm-here");
    let why = super::remove(
        &reg,
        "kid",
        &session,
        &pane,
        Some("pm-here"),
        None,
        super::Broker::Take,
    )
    .expect_err("an unreadable record is not an absent one");

    assert!(!why.is_retryable());
    assert!(
        why.message().contains("launch receipt could not be read"),
        "it names the real reason: {}",
        why.message()
    );
    assert!(
        !why.message().contains("Once you have found that server"),
        "and it must NOT invite a vouch it would not honour: {}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "nothing killed: {:?}",
        pane.terminated()
    );
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        2,
        "both rows stay"
    );
}

/// THE RACE `pmtui-codex` FOUND BY TRACING, not by reproducing it live: the caller's terminal name
/// comes from a registry snapshot the CLI read earlier, while `remove` reloads the row and attests
/// the name derived from THAT. If the id is reused with a different root in between, the attestation
/// clears one session and the kill lands on another — on the same server, so no identity check
/// catches it. SPEC already refuses this ("it MUST report that the session is no longer the one it
/// was deciding about"), and the lease recheck cannot stand in because it revalidates the NEW launch.
///
/// Here the row's root is moved under the registry after the caller computed its name, which is the
/// same disagreement an id reuse produces, and the removal must change NOTHING.
#[test]
fn a_row_that_now_names_another_terminal_is_refused_and_nothing_is_killed() {
    let (_d, reg, root) = fixture();
    let stale = agent_manager::tmux::session_name("alpha", &root);
    Registry::update(&reg, |r| {
        for p in &mut r.projects {
            if p.id == "alpha" {
                p.root = root.join("moved");
            }
        }
    })
    .unwrap();
    let fresh = pane_name(&reg, "alpha");
    assert_ne!(stale, fresh, "the fixture must actually disagree");

    let pane = FakePane::live(&stale, "> a live agent").on_socket("pm-here");
    let why = remove(&reg, "alpha", &stale, &pane).expect_err("refused");

    assert!(!why.is_retryable());
    assert!(
        why.message().starts_with("alpha was not changed:"),
        "the id leads: {}",
        why.message()
    );
    assert!(
        why.message().contains(&fresh) && why.message().contains(&stale),
        "and it names BOTH terminals so a person can see the swap: {}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "nothing may be killed: {:?}",
        pane.terminated()
    );
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "and the row stays"
    );
}

/// The terminal name the CLI would pass for `id`, read from the registry exactly as the CLI reads
/// it. A hand-written literal here used to disagree with the row's own `session_name(id, root)`,
/// which hid the snapshot check `remove` now makes — so fixtures ask the registry instead.
fn pane_name(reg: &std::path::Path, id: &str) -> String {
    let row = Registry::load(reg)
        .unwrap()
        .projects
        .into_iter()
        .find(|p| p.id == id)
        .expect("row is in the registry");
    agent_manager::tmux::session_name(&row.id, &row.root)
}

/// THE PARENT IS ANSWERED. Removing a spawned child writes its `cancelled` receipt, so an agent
/// polling for a child that no longer exists reads an outcome instead of `ready` forever.
#[test]
fn removing_a_spawned_child_answers_its_parent() {
    let (_d, reg, root) = with_child(LaunchKind::Chat);
    let pane = FakePane::default();
    let done = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect("removed");
    assert!(done.warnings.is_empty(), "{:?}", done.warnings);

    let receipt = spawn::read_receipt(&requests_dir(&root), REQ_ID)
        .expect("readable")
        .expect("written");
    assert_eq!(receipt.state, ReceiptState::Cancelled);
    assert_eq!(receipt.kind, LaunchKind::Chat);
    assert!(
        receipt
            .error
            .unwrap()
            .message
            .contains("removed by a human"),
        "it says who ended it"
    );
}

/// A JOB'S RECORDED OUTCOME IS NEVER OVERWRITTEN: the answer the parent already has beats
/// anything a later pass can reconstruct.
#[test]
fn a_jobs_terminal_receipt_survives_the_removal() {
    let (_d, reg, root) = with_child(LaunchKind::Job);
    let dir = requests_dir(&root);
    let settled = spawn::SpawnReceipt {
        schema_version: spawn::RECEIPT_SCHEMA_VERSION,
        request_id: REQ_ID.into(),
        state: ReceiptState::Done,
        claimed_by: None,
        session: None,
        launch_state: None,
        error: None,
        next_action: None,
        kind: LaunchKind::Job,
        args_hash: Some("h".into()),
        result: None,
        work: None,
        updated_at: 1,
    };
    spawn::write_receipt(&dir, &settled).unwrap();

    remove(&reg, "kid", &pane_name(&reg, "kid"), &FakePane::default()).expect("removed");
    let after = spawn::read_receipt(&dir, REQ_ID).unwrap().unwrap();
    assert_eq!(after.state, ReceiptState::Done, "the answer was kept");
}

/// A row that nobody spawned has no parent to answer, and that is not a warning.
#[test]
fn removing_an_ordinary_row_writes_no_receipt() {
    let (_d, reg, root) = fixture();
    let done = remove(
        &reg,
        "alpha",
        &pane_name(&reg, "alpha"),
        &FakePane::default(),
    )
    .expect("removed");
    assert!(done.warnings.is_empty(), "{:?}", done.warnings);
    assert!(!requests_dir(&root).exists(), "nothing was written");
}

/// A child whose parent has LEFT the registry: there is nowhere to write, and the removal still
/// succeeds — a missing parent must not strand the row.
#[test]
fn a_child_whose_parent_is_gone_is_still_removed() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    Registry::update(&reg, |r| r.projects.retain(|p| p.id != "mum")).unwrap();
    remove(&reg, "kid", &pane_name(&reg, "kid"), &FakePane::default()).expect("removed");
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}

/// A FAILED SUBMIT PROOF IS TERMINAL, not retryable: the bytes are in the composer and only a
/// person can clear them. Every other send failure stays ask-again.
#[test]
fn an_unproven_submit_is_the_only_terminal_send_failure() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);

    let unproven =
        FakePane::live_send_fails_with(&session, "> ", agent_manager::tmux::SUBMIT_UNPROVEN);
    let why = send_message(&reg, "alpha", "ship it", None, &unproven).expect_err("refused");
    assert!(!why.is_retryable(), "only a person can clear the box");

    let other = FakePane::live_send_fails_with(&session, "> ", "tmux went away");
    let why = send_message(&reg, "alpha", "ship it", None, &other).expect_err("refused");
    assert!(why.is_retryable(), "{}", why.message());
}

// ---- the failure families, which ARE the exit-code contract ---------------------------

use std::os::unix::fs::PermissionsExt;

/// A WRITE THAT CANNOT HAPPEN AT ALL is TERMINAL, not ask-again: a read-only directory will not
/// become writable by retrying, and `--cadence`/`--tier` both land on it.
#[test]
fn an_unwritable_root_is_terminal_for_every_file_verb() {
    let (dir, reg, root) = fixture();
    let original = std::fs::metadata(&root).unwrap().permissions();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).unwrap();

    let tier = set_tier(&root, &reg, "alpha", Tier::Autopilot).expect_err("refused");
    let cadence = super::set_cadence(&root, &reg, "alpha", 600).expect_err("refused");
    let enabled = {
        // The REGISTRY's own directory, which is the one `try_update` writes in.
        let rd = dir.path();
        let before = std::fs::metadata(rd).unwrap().permissions();
        std::fs::set_permissions(rd, std::fs::Permissions::from_mode(0o555)).unwrap();
        let r = set_enabled(&reg, "alpha", false);
        std::fs::set_permissions(rd, before).unwrap();
        r.expect_err("refused")
    };
    std::fs::set_permissions(&root, original).unwrap();

    for r in [&tier, &cadence, &enabled] {
        assert!(!r.is_retryable(), "{}", r.message());
    }
    assert!(
        tier.message().contains("could not write"),
        "{}",
        tier.message()
    );
    assert!(
        cadence.message().contains("could not set the cadence"),
        "{}",
        cadence.message()
    );
}

/// A CONTENDED LEASE IS ASK-AGAIN for every registry verb, not just the first one written. This is
/// the 3-versus-1 split the whole surface rests on.
#[test]
fn a_contended_lease_is_retryable_for_rename_and_remove_too() {
    let (_d, reg, root) = fixture();
    let lock = agent_manager::lease::write_lock_path(&reg);
    let held =
        agent_manager::lease::acquire_with_retry(&lock, 5, std::time::Duration::from_millis(5))
            .expect("lockable")
            .expect("free");

    let renamed = rename(&reg, "alpha", "Build").expect_err("refused while held");
    assert!(renamed.is_retryable(), "{}", renamed.message());

    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> idle");
    let removed = remove(&reg, "alpha", &session, &pane).expect_err("refused while held");
    assert!(removed.is_retryable(), "{}", removed.message());
    // AND NOTHING WAS KILLED, which is the opposite of what this asserted before the registry write
    // lease became the removal's fence. The kill is INSIDE the leased scope now, so a refusal
    // saying "nothing was changed" is true: it used to kill the agent and then say that.
    // Retryable, so the next attempt reaps the pane; the rule the old order protected — a MISSING
    // row still has its terminal reaped rather than returning early — is untouched, because that
    // kill happens under the lease too.
    // → `docs/decisions.md`, "a removal's fence is the registry write lease, not the broker lock".
    assert!(pane.terminated().is_empty(), "{:?}", pane.terminated());

    drop(held);
    assert_eq!(rename(&reg, "alpha", "Build").unwrap(), Done::Changed);
}

/// A corrupt registry refuses the SEND too, and nothing is typed anywhere.
#[test]
fn send_message_refuses_a_corrupt_registry() {
    let dir = tempfile::tempdir().unwrap();
    let reg = dir.path().join("registry.json");
    std::fs::write(&reg, "{not json").unwrap();
    let pane = FakePane::default();
    let why = send_message(&reg, "alpha", "hi", None, &pane).expect_err("refused");
    assert!(!why.is_retryable());
    assert!(
        why.message().contains("could not read"),
        "{}",
        why.message()
    );
}

/// A ROW WITH NO PARENT HAS NO REQUEST DIRECTORY, and a parent that has left the list has none
/// either — both are `None` rather than a guessed path under the row's own state.
#[test]
fn a_request_directory_needs_a_parent_that_is_still_listed() {
    let (_d, _reg, root) = fixture();
    let mut reg = Registry::default();
    let orphan = row("alpha", &root);
    reg.projects.push(orphan.clone());
    assert_eq!(
        super::parent_requests_dir(&_reg, &reg, &orphan),
        None,
        "nobody spawned it"
    );

    let mut kid = row("kid", &root);
    kid.spawned_by = Some("mum".into());
    assert_eq!(
        super::parent_requests_dir(&_reg, &reg, &kid),
        None,
        "its parent is not in the list"
    );

    reg.projects.push(row("mum", &root));
    assert!(
        super::parent_requests_dir(&_reg, &reg, &kid).is_some(),
        "with the parent listed, the directory resolves"
    );
}

// ---- answering a decision, which is the verb a remote dashboard delegates --------------

use agent_manager::job::{self, AgentLoopState, JobRun};
use agent_manager::pmstate;

/// A session parked on one open question.
fn blocked(root: &std::path::Path, id: &str, stop: &str) -> ProjectPaths {
    let paths = ProjectPaths::for_session(root, id);
    let mut ledger =
        AgentLoopState::fresh(agent_manager::registry::Engine::Claude, Some(300), 1000);
    ledger.run = JobRun::Blocked {
        stop_ids: vec![stop.to_string()],
        since: 1000,
    };
    let mut open = crate::tests::open_stop(stop, pmstate::StopKind::Ambiguity);
    open.question = Some("which path?".into());
    open.options = vec!["left".into(), "right".into()];
    ledger.open_stops = vec![open];
    job::save(&paths, &ledger).unwrap();
    paths
}

/// THE ANSWER REACHES `answers.json`, which is the file the scheduler reads to resume the loop —
/// not the ledger, which the worker owns.
#[test]
fn an_answer_is_appended_for_the_scheduler() {
    let (_d, _reg, root) = fixture();
    let paths = blocked(&root, "alpha", "stop-1");
    assert_eq!(
        super::answer(&root, "alpha", "stop-1", "left").unwrap(),
        Done::Changed
    );
    let answers: Vec<agent_manager::state::Answer> =
        agent_manager::state::read_json(&paths.answers()).unwrap();
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].stop_id, "stop-1");
    assert_eq!(answers[0].answer, "left");
    assert_eq!(answers[0].answered_by, "user", "a human, not the harness");
}

/// A QUESTION THIS HOST HAS ALREADY SETTLED is TERMINAL: a stale overlay on another machine must
/// not be able to answer it twice, and asking again cannot make it open.
#[test]
fn answering_a_question_that_is_not_open_is_terminal() {
    let (_d, _reg, root) = fixture();
    blocked(&root, "alpha", "stop-1");
    let why = super::answer(&root, "alpha", "stop-other", "left").expect_err("refused");
    assert!(!why.is_retryable());
    assert!(
        why.message().contains("not an open question"),
        "{}",
        why.message()
    );
}

/// An EMPTY answer is refused rather than written: the scheduler would resume on nothing.
#[test]
fn an_empty_answer_is_refused() {
    let (_d, _reg, root) = fixture();
    blocked(&root, "alpha", "stop-1");
    for text in ["", "   ", "\n"] {
        let why = super::answer(&root, "alpha", "stop-1", text).expect_err("refused");
        assert!(!why.is_retryable());
        assert!(
            why.message().contains("cannot be empty"),
            "{}",
            why.message()
        );
    }
}

/// A session with NO LEDGER has no open question, and a CORRUPT one is reported rather than read
/// as empty — the same split every verb here keeps.
#[test]
fn an_unreadable_ledger_is_reported_not_read_as_empty() {
    let (_d, _reg, root) = fixture();
    let why = super::answer(&root, "alpha", "stop-1", "left").expect_err("no ledger, no question");
    assert!(
        why.message().contains("not an open question"),
        "{}",
        why.message()
    );

    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    std::fs::write(paths.pmstate(), "{not json").unwrap();
    let why = super::answer(&root, "alpha", "stop-1", "left").expect_err("refused");
    assert!(!why.is_retryable());
    assert!(
        why.message().contains("could not read"),
        "{}",
        why.message()
    );
}

// ---- pause writes BOTH switches and ends the agent ------------------------------------

/// NEITHER SWITCH ALONE IS ENOUGH (`docs/decisions.md`, "`p` writes both switches"). A delegated
/// pause that wrote only `registry.enabled` left the far agent running with autopilot still
/// armed, and reported the same word the local one does — so a remote row read "paused" while its
/// agent kept working and the next resume would restart the driving.
#[test]
fn pause_writes_both_switches_and_ends_the_agent() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> working");

    let p = super::pause(&reg, &root, "alpha", &session, &pane).expect("paused");
    assert_eq!(p.done, Done::Changed);
    assert!(p.dial.is_ok(), "{:?}", p.dial);
    assert!(p.pane.is_ok(), "{:?}", p.pane);

    // 1. the registry switch pmd reads
    assert!(!Registry::load(&reg).unwrap().projects[0].enabled);
    // 2. the dial, in the session's own config, so `m` is what starts it again
    let cfg = agent_manager::state::read_json::<agent_manager::state::Config>(&paths.config())
        .expect("config");
    assert_eq!(cfg.autonomy, Tier::Standard, "autopilot was turned off");
    // 3. the agent's pane
    assert_eq!(pane.terminated(), vec![session]);
}

/// IDEMPOTENT, because this is also `pmtui session --pause` and a retry must not be an error: a
/// row already disabled still has its dial checked and its pane ended.
#[test]
fn pausing_an_already_paused_row_still_finishes_the_other_two_halves() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    // THE DIAL FIRST, THEN THE PAUSE, because arming autopilot now clears a pause — the mirror of
    // this function disarming the dial. Setting them the other way round silently undid the pause
    // this test is about.
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    set_enabled(&reg, "alpha", false).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still going");

    let p = super::pause(&reg, &root, "alpha", &session, &pane).expect("paused");
    assert_eq!(p.done, Done::AlreadyThere, "the registry already said so");
    let cfg = agent_manager::state::read_json::<agent_manager::state::Config>(&paths.config())
        .expect("config");
    assert_eq!(
        cfg.autonomy,
        Tier::Standard,
        "the dial was still turned off"
    );
    assert_eq!(pane.terminated(), vec![session], "and the pane still ended");
}

/// A SESSION WITH NO CONFIG YET has no dial to turn off, and that is not a failure — a fresh
/// remote row is exactly that.
#[test]
fn pausing_a_session_with_no_config_is_not_a_dial_failure() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let p = super::pause(&reg, &root, "alpha", &session, &FakePane::default()).expect("paused");
    assert!(p.dial.is_ok(), "{:?}", p.dial);
}

/// A CORRUPT config is REPORTED rather than silently left armed: the row is paused either way, so
/// the caller names the half that failed instead of failing the pause.
#[test]
fn a_corrupt_config_is_reported_beside_the_pause() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    std::fs::write(paths.config(), "{not json").unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);

    let p = super::pause(&reg, &root, "alpha", &session, &FakePane::default()).expect("paused");
    assert_eq!(p.done, Done::Changed, "the row is paused regardless");
    assert!(p.dial.is_err(), "and the dial half is named");
}

/// A ROW THAT IS GONE refuses, terminally: there is nothing to pause and no root to write under.
#[test]
fn pausing_a_missing_row_is_terminal() {
    let (_d, reg, root) = fixture();
    let why = super::pause(&reg, &root, "ghost", "pm-ghost-1", &FakePane::default())
        .expect_err("refused");
    assert!(!why.is_retryable());
}

/// TWO WRITERS, NOT TWO DASHBOARDS: a dashboard delegating `--answer` to the host that owns the
/// row means that host runs a second pmtui PROCESS writing the same `answers.json`, and the loser
/// of a load-mutate-save race loses a human's typed prose with nothing on screen to say so. So a
/// contended inbox is the RETRYABLE family and writes nothing — asserted against a really-held
/// lock, like the registry's own.
#[test]
fn a_contended_answers_inbox_is_retryable_and_writes_nothing() {
    let (_d, _reg, root) = fixture();
    let paths = blocked(&root, "alpha", "stop-1");
    let lock = agent_manager::lease::write_lock_path(&paths.answers());
    let held =
        agent_manager::lease::acquire_with_retry(&lock, 5, std::time::Duration::from_millis(5))
            .expect("lockable")
            .expect("free");

    let why = super::answer(&root, "alpha", "stop-1", "left").expect_err("refused while held");
    assert!(why.is_retryable(), "contention is ask-again, not give-up");
    assert!(!paths.answers().exists(), "nothing was written");

    drop(held);
    assert_eq!(
        super::answer(&root, "alpha", "stop-1", "left").unwrap(),
        Done::Changed,
        "the same call succeeds once the lease frees"
    );
}

// ---- restart ------------------------------------------------------------------------------
// `pmtui session --restart` runs THIS, so these tests are what stop the verb from reporting a
// success that did not happen.

/// A restart with a pmd that WILL relaunch a driven row — the dashboard's case, where
/// `ensure_daemon` has just run.
fn restart(
    reg: &std::path::Path,
    root: &std::path::Path,
    pane: &crate::tests::FakePane,
) -> Result<super::Restarted, super::Refusal> {
    restart_with_pmd(reg, root, pane, true)
}

fn restart_with_pmd(
    reg: &std::path::Path,
    root: &std::path::Path,
    pane: &crate::tests::FakePane,
    pmd_ready: bool,
) -> Result<super::Restarted, super::Refusal> {
    let session = agent_manager::tmux::session_name("alpha", root);
    super::restart(super::RestartRequest {
        reg_path: reg,
        root,
        id: "alpha",
        session: &session,
        driver: pane,
        pmtui_bin: std::path::Path::new("/usr/bin/pmtui"),
        claude_home: None,
        pmd_ready,
    })
}

/// A ROW NOTHING DRIVES IS RELAUNCHED HERE, on the conversation it already had. Minting a new one
/// would abandon the human's chat, which is the whole reason the launch is shared with `Enter`.
#[test]
fn restarting_an_undriven_row_ends_its_pane_and_starts_the_same_conversation() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Standard).unwrap();
    crate::launch::seed_conversation_id(&reg, "alpha", "11111111-2222-4333-8444-555555555555")
        .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let r = restart(&reg, &root, &pane).expect("restarted");
    assert_eq!(
        r.outcome().map_err(|e| e.message().to_string()),
        Ok(Done::Changed)
    );
    assert!(r.pane.is_ok(), "{:?}", r.pane);
    assert_eq!(pane.terminated(), vec![session.clone()], "the pane ended");
    let launches = pane.launches();
    assert_eq!(launches.len(), 1, "and it was started again: {launches:?}");
    assert_eq!(launches[0].0, session);
    let argv = launches[0].2.join(" ");
    assert!(
        argv.contains("11111111-2222-4333-8444-555555555555"),
        "the same conversation, not a new one: {argv}"
    );
    // The managed pane must reach THIS fleet again, or the agent resolves peers elsewhere.
    let env = pane.launched_env();
    assert_eq!(env[0].1.registry.as_deref(), Some(reg.as_path()));
    assert_eq!(
        env[0].1.pmtui_bin.as_deref(),
        Some(std::path::Path::new("/usr/bin/pmtui"))
    );
}

/// A ROW PMD DRIVES IS NOT LAUNCHED HERE. pmd owns that launch — a second launcher would mint a
/// second conversation — so the pane is ended and pmd is WOKEN through the file it already reads.
#[test]
fn restarting_a_driven_row_ends_its_pane_and_wakes_pmd_instead_of_launching() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    agent_manager::state::write_control(&paths, &agent_manager::state::Control::default()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    let before = agent_manager::state::read_control(&paths)
        .unwrap()
        .wake_generation;
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let r = restart(&reg, &root, &pane).expect("restarted");
    assert!(r.started.is_none(), "pmd owns this launch");
    assert_eq!(pane.terminated(), vec![session], "the pane still ended");
    assert!(pane.launches().is_empty(), "nothing was launched here");
    assert!(
        agent_manager::state::read_control(&paths)
            .unwrap()
            .wake_generation
            > before,
        "pmd was asked to look now"
    );
}

/// NOTHING WOULD BRING IT BACK, so it REFUSES and the pane is left alone. A driven row's relaunch
/// is pmd's, and pmd is optional: killing the agent and reporting "pmd was woken" left a remote
/// autopilot row dead with nothing running and exit 0. The deleted `r` refusal was right about
/// this case.
#[test]
fn restarting_a_driven_row_with_no_pmd_refuses_before_touching_the_pane() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let why = restart_with_pmd(&reg, &root, &pane, false)
        .map(|_| ())
        .expect_err("refused");
    assert!(!why.is_retryable(), "starting a pmd is a human's act");
    assert!(
        why.message().contains("no pmd is running"),
        "the refusal must name what is missing: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "the agent was left alone");
}

/// A PAUSED ROW ON AUTOPILOT is skipped by pmd (it reconciles the enabled rows), so the same
/// refusal applies: the wake would be read by nobody.
#[test]
fn restarting_a_paused_driven_row_refuses_rather_than_waking_nobody() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    set_enabled(&reg, "alpha", false).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let why = restart(&reg, &root, &pane)
        .map(|_| ())
        .expect_err("refused");
    assert!(why.message().contains("paused"), "{}", why.message());
    assert!(pane.terminated().is_empty(), "the agent was left alone");
}

/// A FAILED RELAUNCH IS NOT "DONE". The pane is already gone by then, so the failure cannot be a
/// `Refusal` from the call — `outcome` is what carries the family, and a contended `driver.lock`
/// is the ask-again one.
#[test]
fn a_restart_that_could_not_start_the_agent_is_not_reported_as_done() {
    use crate::app::StandardStart;

    let pane_failed = super::Restarted {
        done: Done::Changed,
        pane: Err("tmux said no".into()),
        started: None,
    };
    let why = pane_failed.outcome().map(|_| ()).expect_err("not done");
    assert!(!why.is_retryable());
    assert!(why.message().contains("could not stop the agent"));

    let busy = super::Restarted {
        done: Done::Changed,
        pane: Ok(()),
        started: Some(StandardStart::NotStarted(
            "pmd is already starting this session".into(),
        )),
    };
    let why = busy.outcome().map(|_| ()).expect_err("not done");
    assert!(
        why.is_retryable(),
        "something else is starting it right now"
    );

    let broken = super::Restarted {
        done: Done::Changed,
        pane: Ok(()),
        started: Some(StandardStart::NotStarted("claude is not on PATH".into())),
    };
    assert!(
        !broken
            .outcome()
            .map(|_| ())
            .expect_err("not done")
            .is_retryable()
    );

    // The agent IS running in both of these.
    for started in [
        StandardStart::Running,
        StandardStart::RunningWithWarning("conversation id unrecorded".into()),
    ] {
        let ok = super::Restarted {
            done: Done::Changed,
            pane: Ok(()),
            started: Some(started),
        };
        assert_eq!(
            ok.outcome().map_err(|e| e.message().to_string()),
            Ok(Done::Changed)
        );
    }
}

/// A JOB IS NOT A SESSION, and the refusal is terminal: retrying cannot make it one.
#[test]
fn restarting_a_job_row_is_terminal() {
    let (_d, reg, root) = fixture();
    let mut registry = Registry::load(&reg).unwrap();
    registry.projects[0].launch = Some(LaunchRecord {
        server: None,
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    registry.save(&reg).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");
    let why = restart(&reg, &root, &pane)
        .map(|_| ())
        .expect_err("refused");
    assert!(!why.is_retryable());
    assert!(pane.terminated().is_empty(), "the pane was left alone");
}

/// A DRIVEN RESTART WHOSE WAKE CANNOT BE WRITTEN must say so rather than report a restart. The
/// pane is already ended by then — pmd is the only thing that would bring it back, and a wake
/// request that was not written is one nobody will read.
#[test]
fn a_driven_restart_that_cannot_write_the_wake_says_so() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    // UNPARSEABLE control.json: `start_driving_now` reads before it writes, so this is the
    // failure a full disk or a half-written file produces.
    std::fs::write(paths.control(), "{not json").unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let why = restart(&reg, &root, &pane)
        .map(|_| ())
        .expect_err("refused");
    assert!(
        why.message().contains("could not wake pmd"),
        "{}",
        why.message()
    );
}

/// PAUSE REPORTS THE DIAL IT COULD NOT TURN. The row is paused either way — the registry switch is
/// the outcome — but an autopilot dial left on comes back by itself on the next resume, so the
/// caller has to be able to say it.
#[test]
fn pause_reports_a_dial_it_could_not_turn_off() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    // A DIRECTORY where the config file belongs: the read succeeds from the autopilot write above,
    // and the write back cannot land.
    std::fs::remove_file(paths.config()).unwrap();
    std::fs::create_dir(paths.config()).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let p = super::pause(&reg, &root, "alpha", &session, &pane).expect("paused");
    assert_eq!(p.done, Done::Changed, "the registry switch still went");
    assert!(p.dial.is_err(), "and the dial failure is reported");
    assert_eq!(pane.terminated(), vec![session], "the pane still ended");
}

// ---- resume flips the switch AND starts the agent -------------------------------------

/// THE SWITCH ALONE IS NOT A RESUME, which is the mirror of `pause_writes_both_switches...`.
/// `pause` KILLS the agent, so `--resume` being `set_enabled(true)` alone brought a row back
/// enabled with a DEAD PANE — the dashboard drew it red with an empty preview, and on Standard
/// nothing would ever start it. Reported by the human on a remote row: "it doesn't display
/// anything, and render the color red on status. i have to go to the host to press enter into
/// pmtui to fix it." `Enter` on a LOCAL paused row always started the agent; only the delegated
/// verb did not. See `docs/decisions.md`.
#[test]
fn resume_starts_a_standard_rows_agent_and_does_not_only_flip_the_switch() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    set_enabled(&reg, "alpha", false).unwrap();
    // Standard is the case that cannot recover on its own: no pmd will ever start it.
    super::set_tier(&root, &reg, "alpha", Tier::Standard).unwrap();
    let pane = FakePane::default();

    let r = super::resume(super::ResumeRequest {
        reg_path: &reg,
        root: &root,
        id: "alpha",
        driver: &pane,
        pmtui_bin: std::path::Path::new("/usr/bin/pmtui"),
        claude_home: None,
        pmd_ready: false,
    })
    .expect("resumed");

    // 1. the registry switch pmd reads
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
    assert_eq!(r.done, Done::Changed);
    // 2. AND THE AGENT. This is the half that was missing.
    assert!(
        r.started.is_some(),
        "a Standard row must have its agent started, not just be enabled"
    );
    assert!(
        !pane.launches().is_empty(),
        "nothing was launched, so the row came back enabled with a dead pane"
    );
    // 3. and the outcome is honest about it
    assert!(r.outcome().is_ok(), "{:?}", r.outcome().err());
}

/// A DRIVEN ROW IS pmd'S TO START, so resume wakes it rather than launching behind its back — and
/// when there is no pmd to wake, the outcome SAYS SO instead of reporting plain success. That is
/// the whole defect: "resumed" while nothing runs.
#[test]
fn resuming_a_driven_row_with_no_pmd_refuses_rather_than_claiming_success() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    set_enabled(&reg, "alpha", false).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    let pane = FakePane::default();

    let r = super::resume(super::ResumeRequest {
        reg_path: &reg,
        root: &root,
        id: "alpha",
        driver: &pane,
        pmtui_bin: std::path::Path::new("/usr/bin/pmtui"),
        claude_home: None,
        pmd_ready: false,
    })
    .expect("the switch is still flipped");

    // The row IS resumed — the write happened and a retry must not undo it.
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
    // But nothing will start it, and the outcome refuses rather than reporting done.
    let err = r.outcome().expect_err("nothing started it");
    assert!(
        format!("{err:?}").contains("no pmd"),
        "the refusal must name why: {err:?}"
    );
    assert!(
        pane.launches().is_empty(),
        "a driven row is pmd's to start; resume must not launch behind its back"
    );
}

/// IDEMPOTENT, because this is also `pmtui session --resume` and a retry must be safe: an
/// already-enabled row still has its agent started. That is the case a human hits by pressing
/// Enter twice on a row whose pane died.
#[test]
fn resuming_an_already_enabled_row_still_starts_its_agent() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Standard).unwrap();
    let pane = FakePane::default();

    let r = super::resume(super::ResumeRequest {
        reg_path: &reg,
        root: &root,
        id: "alpha",
        driver: &pane,
        pmtui_bin: std::path::Path::new("/usr/bin/pmtui"),
        claude_home: None,
        pmd_ready: false,
    })
    .expect("resumed");
    assert_eq!(r.done, Done::AlreadyThere, "the registry already said so");
    assert!(
        !pane.launches().is_empty(),
        "and the agent was still started"
    );
}

/// A LIVE AGENT IS LEFT ALONE, and the harm the guard prevents is a REGISTRY WRITE. Real tmux is
/// idempotent (`LaunchOutcome::AlreadyAlive`), so no second process starts; but `start_undriven`
/// cannot tell that from a fresh start, so with no recorded conversation id `seed_conversation_id`
/// writes a freshly MINTED uuid into `registry.json` for the live session — an id that agent never
/// had — and the next restart resumes on it, losing the human's chat. `FakePane` is not idempotent,
/// which is why reverting the guard shows a second launch here; the registry write is the real
/// consequence. My first comment on this guard named the wrong harm; review corrected it.
#[test]
fn resuming_a_row_whose_agent_is_already_running_starts_no_second_one() {
    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Standard).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    // The pane IS alive — the case `pause` normally rules out and a retry does not.
    let pane = FakePane::live(&session, "> still working");

    let r = super::resume(super::ResumeRequest {
        reg_path: &reg,
        root: &root,
        id: "alpha",
        driver: &pane,
        pmtui_bin: std::path::Path::new("/usr/bin/pmtui"),
        claude_home: None,
        pmd_ready: false,
    })
    .expect("resumed");

    assert!(
        Registry::load(&reg).unwrap().projects[0].enabled,
        "still enabled"
    );
    assert!(
        pane.launches().is_empty(),
        "a second agent was started on a live conversation: {:?}",
        pane.launches()
    );
    assert!(
        r.outcome().is_ok(),
        "and it is not an error: {:?}",
        r.outcome().err()
    );
}

/// `Resumed::outcome` ARM BY ARM, constructed rather than provoked — the same way
/// `Restarted::outcome` is pinned above. The agent IS running in both of the first two, so a
/// warning about what was not RECORDED must not read as a failed resume.
#[test]
fn a_resume_outcome_names_the_family_of_every_arm() {
    use crate::app::StandardStart;

    for started in [
        StandardStart::Running,
        StandardStart::RunningWithWarning("conversation id unrecorded".into()),
    ] {
        let r = super::Resumed {
            done: Done::Changed,
            started: Some(started),
            woken: Ok(()),
            already_running: false,
        };
        assert!(r.outcome().is_ok(), "the agent is running");
    }
    // "already starting" is something else doing this right now — ask again.
    let busy = super::Resumed {
        done: Done::Changed,
        started: Some(StandardStart::NotStarted(
            "pmd is already starting this session".into(),
        )),
        woken: Ok(()),
        already_running: false,
    };
    assert!(
        busy.outcome().expect_err("refused").is_retryable(),
        "a contended start is ask-again"
    );
    // Anything else that stopped the agent coming back is terminal.
    let dead = super::Resumed {
        done: Done::Changed,
        started: Some(StandardStart::NotStarted("tmux is gone".into())),
        woken: Ok(()),
        already_running: false,
    };
    assert!(!dead.outcome().expect_err("refused").is_retryable());
    // A driven row with no pmd: the switch is flipped and NOTHING will start it, which is the
    // dishonest half of the original bug.
    let unwoken = super::Resumed {
        done: Done::Changed,
        started: None,
        woken: Err("no pmd is running there".into()),
        already_running: false,
    };
    assert!(unwoken.outcome().is_err(), "must not report done");
    // pmd woken, launch is its job: done.
    let woken = super::Resumed {
        done: Done::AlreadyThere,
        started: None,
        woken: Ok(()),
        already_running: false,
    };
    assert!(woken.outcome().is_ok());
}

/// A DRIVEN ROW WHOSE pmd CANNOT BE WOKEN is a refusal, not a resume. `start_driving_now` writes
/// the human-owned request file pmd consumes; if that write fails the switch is flipped and pmd
/// will not look until its next cadence, so the caller must not report the agent as back. This arm
/// had zero coverage — CI's function gate caught it, which is also why the gate counts functions
/// and not only lines.
#[test]
fn a_driven_resume_that_cannot_wake_pmd_refuses() {
    use std::os::unix::fs::PermissionsExt;

    let (_d, reg, root) = fixture();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.daemon_dir()).unwrap();
    set_enabled(&reg, "alpha", false).unwrap();
    super::set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    let pane = FakePane::default();

    // `control.json` cannot be written, so the wake request cannot be recorded. Its own directory
    // is made read-only, because `write_atomic` does `create_dir_all` and would otherwise just
    // recreate a path that was merely missing.
    let control_dir = paths.control().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&control_dir).unwrap();
    let original = std::fs::metadata(&control_dir).unwrap().permissions();
    std::fs::set_permissions(&control_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let r = super::resume(super::ResumeRequest {
        reg_path: &reg,
        root: &root,
        id: "alpha",
        driver: &pane,
        pmtui_bin: std::path::Path::new("/usr/bin/pmtui"),
        claude_home: None,
        // A pmd IS there — this is the write failing, not the daemon being absent.
        pmd_ready: true,
    });
    std::fs::set_permissions(&control_dir, original).unwrap();

    let resumed = r.expect("the switch is still flipped");
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
    let err = resumed.outcome().expect_err("pmd was not woken");
    assert!(
        err.message().contains("could not wake pmd"),
        "the refusal must name why: {err:?}"
    );
    assert!(
        pane.launches().is_empty(),
        "a driven row is pmd's to start; resume must not launch instead"
    );
}

// ---- the SUBSTITUTION guard: a matching socket name is not a matching server ----------------

/// A registry holding one launched row that RECORDS the server it ran on, which is what every row
/// this build launches as a job does. `socket` is the fake's own, so the endpoint PLACES the row
/// here and only the identity is left to decide.
fn launched_on(server: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    let mut launched = row("alpha", &root);
    launched.launch = Some(LaunchRecord {
        server: Some(server.to_string()),
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Job,
        branch: Some("pm/alpha".into()),
        base_commit: None,
        land_target: None,
        socket: Some("pm-test".into()),
    });
    reg.projects.push(launched);
    reg.save(&reg_path).unwrap();
    (dir, reg_path, root)
}

/// THE REPRODUCED DEFECT, AT THE ARM THAT ADMITS IT. A replacement server answering the launch's
/// socket name has no same-named pane, so the kill it would receive answers `AlreadyGone` and
/// `kill_is_settled` is satisfied — `pmtui-codex` took a live job's checkout exactly that way. The
/// identity has to decide before anything is killed, and NOTHING may be killed on a stranger.
/// → `docs/decisions.md`, "a kill on a stranger is not a kill".
#[test]
fn remove_refuses_when_another_server_answers_the_launchs_socket() {
    let (_d, reg, root) = launched_on("fake:1");
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working").on_server("stranger:2");

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(!why.is_retryable(), "{}", why.message());
    assert!(
        why.message().starts_with("alpha was not changed:"),
        "the refusal leads with the id: {}",
        why.message()
    );
    assert!(
        why.message().contains("stranger:2"),
        "and NAMES who answered, which is the only thing that explains the refusal: {}",
        why.message()
    );
    // CODEX'S REQUIREMENT: name what was kept and where. A refusal that does not is one a person
    // cannot act on, and it is the whole reason retaining is acceptable here.
    assert!(
        why.message().contains("Kept:") && why.message().contains("pm/alpha"),
        "and names the branch it kept: {}",
        why.message()
    );
    // NOTHING WAS KILLED. The earlier `Killed` guard refuses AFTER the kill; this one refuses
    // BEFORE it, because a kill on a stranger has already done the damage by then.
    assert!(
        pane.terminated().is_empty(),
        "no kill was attempted on a server that is not this launch's"
    );
    assert!(
        agent_manager::tmux::Driver::is_alive(&pane, &session).unwrap(),
        "and the pane that answered is untouched"
    );
}

/// A SERVER THAT WILL NOT SAY WHICH IT IS CANNOT CLEAR THIS ROW EITHER, and `pmtui-codex` rejected
/// both ways out: an address-only fallback supplies no identity, and a human "remove anyway" cannot
/// consent on behalf of whoever else owns that name. So the row STAYS, and the refusal says so.
#[test]
fn remove_refuses_when_the_answering_server_will_not_identify_itself() {
    let (_d, reg, root) = launched_on("fake:1");
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working").nameless();

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(
        why.message().contains("did not say which it is"),
        "the refusal gives the reason `attest` gave: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "and nothing was killed");
}

/// THE LAUNCH'S OWN SERVER STILL DECIDES, both ways. A matching identity is the one case where this
/// process may go on and end the terminal — otherwise the guard would strand every row it was meant
/// to protect, which is the dead end this product has already refused once.
#[test]
fn remove_proceeds_when_the_launchs_own_server_answers() {
    let (_d, reg, root) = launched_on(crate::tests::FAKE_SERVER);
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working");

    remove(&reg, "alpha", &session, &pane).expect("its own server answered, so it may be removed");

    assert_eq!(
        pane.terminated(),
        vec![session],
        "and the terminal was ended"
    );
}

/// A PROVED ABSENCE IS NOT KILLED AGAIN. The launch's own server answered the identity-aware
/// listing and said the pane is gone — better evidence than any kill's own diagnostic, and obtained
/// one command earlier. Issuing a kill anyway could only reach a session that took this name on that
/// same incarnation in between, which is the residual `pmtui-codex` raised. The row is still
/// removed; it is the speculative kill that goes.
/// → `docs/decisions.md`, "a proved absence is not killed again".
#[test]
fn a_launch_its_own_server_calls_gone_is_removed_without_a_second_kill() {
    let (_d, reg, root) = launched_on(crate::tests::FAKE_SERVER);
    let session = agent_manager::tmux::session_name("alpha", &root);
    // Not alive, so `observe_server` answers with this launch's identity and `present: false`.
    let pane = FakePane::default();

    remove(&reg, "alpha", &session, &pane)
        .expect("its own server proved it gone, so it is removed");

    assert!(
        pane.terminated().is_empty(),
        "nothing may be killed once the launch's own server proved absence: {:?}",
        pane.terminated()
    );
    assert!(
        Registry::load(&reg).unwrap().projects.is_empty(),
        "and the row is gone"
    );
}

/// A DRIVER WITH NO SOCKET STILL HAS AN IDENTITY TO PROVE. `reach_for_removal` used to return early
/// for one, handing back an UNBOUND kill for a row that records an incarnation perfectly well.
/// `pmtui-codex` called it a driver-contract hole because today's CLI always passes a socket — which
/// is exactly the kind of claim that rots. Comparing sockets needs `ours`; proving an incarnation
/// does not, so only the comparison is skipped.
/// → `docs/decisions.md`, "a driver with no socket still has an identity to prove".
#[test]
fn a_driver_without_a_socket_still_binds_the_kill_to_the_recorded_identity() {
    let (_d, reg, root) = launched_on(crate::tests::FAKE_SERVER);
    let session = agent_manager::tmux::session_name("alpha", &root);
    // Live, so the attestation answers `StillRunning` and the kill is the one under test.
    let pane = FakePane::live(&session, "> still working")
        .socket_unknown()
        .replaced_after_probe("stranger:2");

    let why = remove(&reg, "alpha", &session, &pane)
        .expect_err("a replacement must still be caught without a socket to compare");

    assert!(
        why.message()
            .contains("nothing proved its terminal was killed"),
        "the kill was bound and refused the stranger: {}",
        why.message()
    );
    assert!(
        agent_manager::tmux::Driver::is_alive(&pane, &session).unwrap(),
        "and the pane on the server this launch did not run on was NOT killed"
    );
}

/// THE PROBE CLEARED ONE SERVER AND THE KILL WOULD HAVE REACHED ANOTHER. The check above runs
/// `observe_server`, and an unbound `terminate` is a SECOND connection to the same ADDRESS — a
/// socket path is an address, and the process behind it can change in between, which `AlreadyGone`
/// and `Confirmed` alike cannot see. Measured on 3.6a, twice on two machines: a kill bound to a
/// wrong incarnation exits **0** with the target still alive, so the exit code is no defence either.
///
/// Here the identity check passes and the replacement is in place by the time the kill lands, so the
/// bound kill must refuse and the files must stay. → `docs/decisions.md`, "a kill reaches the server
/// the probe cleared".
#[test]
fn remove_refuses_when_the_server_changed_between_the_probe_and_the_kill() {
    let (_d, reg, root) = launched_on(crate::tests::FAKE_SERVER);
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> still working").replaced_after_probe("stranger:2");

    let why = remove(&reg, "alpha", &session, &pane).expect_err("refused");

    assert!(!why.is_retryable(), "{}", why.message());
    assert!(
        why.message()
            .contains("nothing proved its terminal was killed"),
        "the kill proved nothing, which is the guard that must catch this: {}",
        why.message()
    );
    assert!(
        agent_manager::tmux::Driver::is_alive(&pane, &session).unwrap(),
        "and the pane was NOT killed on a server this launch did not run on"
    );
    assert!(
        std::fs::read_to_string(&reg).unwrap().contains("alpha"),
        "so the row and its files are kept"
    );
}

/// A CHAT CHILD RECORDS NO IDENTITY BY DESIGN, so the guard must not touch it. `pmtui-codex` warned
/// that an unconditional rule would strand every NEW chat row and not merely a legacy job, and
/// recording identity at `launch_interactive` was already designed, reviewed and REFUSED.
/// → `docs/decisions.md`, "a chat child records no server incarnation, and that is correct".
///
/// IT MUST BE A REAL LAUNCHED ROW. A row with no `launch` at all takes `Endpoint::Unknown` and never
/// reaches the guarded arm, so a fixture row would pass this test without testing it — caught by
/// mutation, when scoping the guard to every launched row left this assertion green.
#[test]
fn remove_leaves_a_chat_child_that_records_no_server_on_its_old_path() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    let mut chat = row("alpha", &root);
    chat.launch = Some(LaunchRecord {
        // WHAT `launch_interactive` RECORDS: an endpoint, and deliberately no identity.
        server: None,
        socket: Some("pm-test".into()),
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Chat,
        branch: None,
        base_commit: None,
        land_target: None,
    });
    reg.projects.push(chat);
    reg.save(&reg_path).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    // A STRANGER ANSWERS, and it still goes ahead: with nothing recorded there is nothing to
    // compare, so this row keeps exactly the behaviour it had before the guard existed.
    let pane = FakePane::live(&session, "> chatting").on_server("stranger:2");

    remove(&reg_path, "alpha", &session, &pane)
        .expect("a chat child records no identity, so the guard must not reach it");

    assert_eq!(pane.terminated(), vec![session]);
}

/// The spawn-broker lock, held the way another process holds it: `flock` is per open file
/// description, so a second `try_acquire` here contends exactly as a second process does.
fn hold_the_broker_lock(reg: &std::path::Path) -> agent_manager::lease::ProjectLease {
    agent_manager::lease::try_acquire(&agent_manager::lease::spawn_broker_lock_path(reg))
        .expect("the lock opened")
        .expect("nothing else holds it")
}

/// A JOB IS REMOVED ONLY UNDER THE BROKER LEASE, AND `remove` IS WHERE THAT IS ENFORCED.
///
/// The dashboard's `d` carried this gate alone, so `pmtui session --remove` — including over ssh,
/// where it is how a remote row is closed — reached this function without it, while the broker was
/// free to be mid-harvest on the same child. `pmtui broker` then made a second brokering process a
/// routine thing to have running. Measured by `pmtui-codex`.
/// → `docs/decisions.md`, "a job is removed under the broker lease, whoever asked".
#[test]
fn a_job_is_refused_while_another_process_brokers() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let _held = hold_the_broker_lock(&reg);
    let pane = FakePane::default();

    let why = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect_err("refused");

    // RETRYABLE, AND IT ASKED. This asserted `!is_retryable` and that the refusal "names what to
    // stop", which was the defect rather than the contract: `broker_loop` honours a yield request
    // BEFORE its own debt, so a draining holder hands over on its next frame and retrying is exactly
    // what helps. Measured on a live fleet, where `Stop it, then remove again` sent a human to kill
    // a broker that was willing to hand over for 2h30m.
    // → `docs/decisions.md`, "a refusal that says stop a process must have tried asking it first".
    assert!(
        why.is_retryable(),
        "a held lease is answered by running it again: {}",
        why.message()
    );
    assert!(
        why.message().contains("asked to hand the lease over"),
        "and the caller is told the ask was made: {}",
        why.message()
    );
    // AND IT IS NO LONGER WAITING. The claim is a HELD shared lock, so it ends with the attempt:
    // nothing is left for an unrelated later broker to stand aside for, and nothing had to be
    // deleted to achieve that — which is what a `SIGKILL` used to skip.
    // → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
    crate::tests::wait_until_free(&agent_manager::lease::broker_waiters_path(&reg));
    assert_eq!(
        agent_manager::lease::is_held(&agent_manager::lease::broker_waiters_path(&reg)).unwrap(),
        Some(false),
        "the waiters file is there and nobody holds it once the attempt gives up"
    );
    assert!(
        pane.terminated().is_empty(),
        "and it refuses BEFORE the kill: {:?}",
        pane.terminated()
    );
    assert!(
        Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "kid"),
        "the row is still there"
    );
}

/// AND THE HOLDER DOES NOT REFUSE ITSELF. A dashboard that already brokers holds the lock for every
/// row, so asking `remove` to take it again would make the broker the one process that cannot
/// remove a job.
#[test]
fn the_process_that_already_brokers_removes_the_job() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let _held = hold_the_broker_lock(&reg);

    super::remove(
        &reg,
        "kid",
        &pane_name(&reg, "kid"),
        &FakePane::default(),
        None,
        None,
        super::Broker::Held,
    )
    .expect("removed");

    assert!(
        !Registry::load(&reg)
            .unwrap()
            .projects
            .iter()
            .any(|p| p.id == "kid"),
        "the row is gone"
    );
}

/// AND THE GATE IS THE JOB'S ALONE. A person's own session has no broker to race, so a broker
/// running elsewhere must not stop them closing it.
#[test]
fn an_ordinary_row_is_removed_while_another_process_brokers() {
    let (_d, reg, root) = fixture();
    let _held = hold_the_broker_lock(&reg);
    let session = agent_manager::tmux::session_name("alpha", &root);

    remove(&reg, "alpha", &session, &FakePane::live(&session, "> idle")).expect("removed");

    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}

/// THREE ANSWERS, NOT TWO, for a scheduled row: there, not there, and could not tell.
#[test]
fn an_unreadable_scheduler_directory_is_not_the_absence_of_a_parent() {
    let (_d, reg_path, root) = fixture();
    let reg = Registry::default();
    let mut job = row("sched", &root);
    job.launch = Some(agent_manager::registry::LaunchRecord {
        request_id: "0b6f4a52-3c1d-4f7e-9a80-5e2d7c91b3a4".into(),
        args_hash: "hash".into(),
        state: agent_manager::registry::LaunchState::Started,
        kind: agent_manager::registry::LaunchKind::Job,
        outcome: None,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
        server: None,
    });
    let dir =
        agent_manager::spawn::requests_dir(&agent_manager::scheduler::request_root(&reg_path));
    let unreadable = || {
        super::find_requests_dir(&reg_path, &reg, &job).is_err_and(|why| why.is_retryable())
            && super::write_cancel_receipt(&reg_path, &reg, &job, "why", "am").is_err()
    };

    assert!(unreadable(), "no directory");
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::fs::write(&dir, "").unwrap();
    assert!(unreadable(), "a file where the directory belongs");
    std::fs::remove_file(&dir).unwrap();
    std::fs::create_dir(&dir).unwrap();
    assert_eq!(
        super::find_requests_dir(&reg_path, &reg, &job).unwrap(),
        None,
        "a readable directory holding neither file"
    );

    // Listable but not searchable: the directory check passes and each file's `stat` is refused.
    use std::os::unix::fs::PermissionsExt;
    let mode =
        |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o600);
    let refused = unreadable();
    mode(0o700);
    assert!(
        refused,
        "a file that cannot be stat'ed is not an absent one"
    );
}

/// THE MESSAGE PATH IS GUARDED BY THE SAME COMPARISON, asked before the pane is touched. Measured by
/// `pmtui-codex`: with the row recreated under a different root, this reported `Changed` against the
/// REPLACEMENT, whose new pane was the only one live, while the composer still held the old root.
#[test]
fn a_message_refuses_a_row_that_is_not_the_one_it_was_composed_for() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    Registry::update(&reg, |r| {
        r.projects[0].instance_id = Some("the-one-here-now".into());
    })
    .unwrap();

    let pane = FakePane::live(&session, "> ");
    let why = send_message(&reg, "alpha", "ship it", Some("what-i-composed-for"), &pane)
        .expect_err("refused");
    assert!(!why.is_retryable(), "a new composer, not a retry");
    assert!(why.is_stale(), "the draft must survive this: {why:?}");
    assert!(
        why.message().contains("identity changed"),
        "it says which fact refused it: {}",
        why.message()
    );
    assert!(pane.sends().is_empty(), "NOTHING was typed");

    // The row it WAS composed for still takes the message, so this is a precondition not a wall.
    assert_eq!(
        send_message(&reg, "alpha", "ship it", Some("the-one-here-now"), &pane).unwrap(),
        Done::Changed
    );
}

/// A ROW WITH NO IDENTITY YET refuses a guarded verb and names the migration, which is a DIFFERENT
/// fact from an identity that changed: one is waiting on an operation, the other is a replacement.
/// Collapsing them would teach the first person to meet the harmless case to ignore the dangerous
/// one.
#[test]
fn a_guarded_verb_on_an_unstamped_row_names_the_migration() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> ");

    let why = send_message(&reg, "alpha", "ship it", Some("what-i-composed-for"), &pane)
        .expect_err("refused");
    assert!(why.is_stale());
    assert!(
        why.message().contains("migration"),
        "it names what is missing: {}",
        why.message()
    );
    assert!(pane.sends().is_empty());

    // And the same fact through the removal arm, which shares the comparison.
    let gone = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        None,
        Some("what-i-confirmed"),
        super::Broker::Take,
    )
    .expect_err("refused");
    assert!(gone.is_stale());
    assert!(gone.message().contains("migration"), "{}", gone.message());
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "the row is still listed"
    );
}

/// AND A ROW THAT LEFT THE LIST refuses rather than falling through to reap an orphan pane: a caller
/// that named an instance is deciding about a session, and that session is not here.
#[test]
fn a_guarded_removal_of_a_row_that_is_gone_changes_nothing() {
    let (_d, reg, root) = fixture();
    let session = agent_manager::tmux::session_name("alpha", &root);
    Registry::update(&reg, |r| r.projects.clear()).unwrap();

    let pane = FakePane::live(&session, "> ");
    let why = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        None,
        Some("what-i-confirmed"),
        super::Broker::Take,
    )
    .expect_err("refused");
    assert!(why.is_stale());
    assert!(
        why.message().contains("no longer listed"),
        "{}",
        why.message()
    );
    assert!(
        pane.terminated().is_empty(),
        "and it did NOT fall through to the rowless cleanup"
    );
}

/// A REFUSED TIER WRITE MUST NOT LEAVE THE DIAL MOVED.
///
/// `pmtui-codex` measured the old order on a real scratch registry: pause `alpha`, hold
/// `registry.json.write.lock`, then ask for autopilot. The answer was exit 3 `busy`
/// `changed:false` — and `config.json` already said autopilot while the row stayed
/// `enabled:false`. `Daemon`'s sweep returns on `!p.enabled` before it reads the tier, so a row in
/// that state is driven by nothing and says so to nobody.
#[test]
fn a_contended_registry_leaves_the_dial_where_it_was() {
    let (_d, reg, root) = fixture();
    let config = ProjectPaths::for_session(&root, "alpha").config();
    // Paused, and Standard: the state `p` leaves behind.
    set_enabled(&reg, "alpha", false).unwrap();
    assert!(!config.exists(), "nothing has touched the dial yet");

    // Another writer holds the lease for the whole attempt.
    let lock = agent_manager::lease::write_lock_path(&reg);
    let held =
        agent_manager::lease::acquire_with_retry(&lock, 2, std::time::Duration::from_millis(5))
            .expect("the probe runs")
            .expect("the lock is free to take");

    let why = set_tier(&root, &reg, "alpha", Tier::Autopilot).expect_err("refused");
    assert!(
        why.is_retryable(),
        "a contended lease is the retryable family: {why:?}"
    );
    assert!(
        !config.exists(),
        "and the dial was NOT moved for a change that did not happen"
    );
    assert!(
        !Registry::load(&reg).unwrap().projects[0].enabled,
        "the row is still paused"
    );

    // Released, the same ask lands both halves.
    drop(held);
    assert_eq!(
        set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap(),
        Done::Changed
    );
    assert!(
        config.exists(),
        "the dial moved once the pause could be lifted"
    );
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
}

/// AND AN ALREADY-AUTOPILOT ROW STILL GETS ITS PAUSE LIFTED, which is the case the reorder must not
/// drop: the dial does not move, so only `set_enabled` has anything to do.
#[test]
fn arming_a_paused_row_that_is_already_autopilot_still_resumes_it() {
    let (_d, reg, root) = fixture();
    set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap();
    set_enabled(&reg, "alpha", false).unwrap();

    assert_eq!(
        set_tier(&root, &reg, "alpha", Tier::Autopilot).unwrap(),
        Done::Changed,
        "lifting the pause alone is a change"
    );
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A CONTENDED JOIN IS PART OF THE WAIT, NOT THE END OF IT.
///
/// `is_held` holds the waiters file EXCLUSIVELY for the microseconds of its test, so a waiter
/// landing in that window gets `Ok(None)`. The first version gave up there and reported that the
/// holder "had not done so within the wait" — having neither waited nor registered. `pmtui-codex`
/// measured it against a real drain on a `Ready` job: exit 3 in 2ms, no request registered, while
/// the same-version positive control took 429ms and exit 0. 5,254 of 100,000 real joins answered
/// `None` under continuous probing from another process.
///
/// Here the waiters file is held exclusively for the whole attempt, which is that race made
/// permanent, so the refusal must name what actually happened.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
#[test]
fn a_removal_that_can_never_join_the_waiters_says_so_rather_than_claiming_a_wait() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let _broker = hold_the_broker_lock(&reg);
    // Held EXCLUSIVELY, so every `join_waiters` in the attempt answers `None`.
    let waiters = agent_manager::lease::broker_waiters_path(&reg);
    let _blocked =
        crate::tests::acquire_free_lease(&waiters).expect("the waiters file is free to hold");
    let pane = FakePane::default();

    let why = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect_err("refused");

    assert!(why.is_retryable(), "{}", why.message());
    assert!(
        why.message().contains("could not register as waiting"),
        "it names the join it never made: {}",
        why.message()
    );
    assert!(
        !why.message().contains("within the wait"),
        "and must NOT claim a wait it never ran: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "and nothing was killed");
}

/// AND AN I/O FAULT IS NOT CONTENTION. codex reached this with the waiters path as a DIRECTORY and
/// got the same 2ms "had not done so within the wait", which points a reader at the holder instead
/// of at the broken path. The cause has to travel.
#[test]
fn a_waiters_path_that_cannot_be_opened_is_reported_with_its_cause() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let _broker = hold_the_broker_lock(&reg);
    std::fs::create_dir_all(agent_manager::lease::broker_waiters_path(&reg)).unwrap();
    let pane = FakePane::default();

    let why = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect_err("refused");

    assert!(
        why.message().contains("waiters file") && why.message().contains("could not be opened"),
        "it blames the path, not the holder: {}",
        why.message()
    );
    assert!(
        !why.message().contains("within the wait"),
        "and claims no wait: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "and nothing was killed");
}

/// AND THE RETRY IS REAL: a join contended at first and free later still registers.
///
/// This is the half `a_removal_that_can_never_join_...` cannot see, because a permanently held
/// waiters file ends in the same refusal whether the loop retries or breaks on the first `None` —
/// a mutation that replaced the retry with a `break` left that test green. Here the waiters file
/// frees mid-attempt, so only a retrying join reaches it, and the refusal must then be the one
/// about the WAIT rather than the one about registering.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
#[test]
fn a_join_contended_at_first_still_registers_once_the_file_frees() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let _broker = hold_the_broker_lock(&reg);
    let waiters = agent_manager::lease::broker_waiters_path(&reg);
    let blocked =
        crate::tests::acquire_free_lease(&waiters).expect("the waiters file is free to hold");
    // Freed while the removal is retrying its join, which no first-attempt-only loop can survive.
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        drop(blocked);
    });
    let pane = FakePane::default();

    let why = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect_err("the broker kept it");
    releaser.join().unwrap();

    assert!(
        why.message().contains("within the wait"),
        "it joined on a later attempt and then waited, so the refusal is about the HOLDER: {}",
        why.message()
    );
    assert!(
        !why.message().contains("could not register as waiting"),
        "and NOT about a join it eventually made: {}",
        why.message()
    );
}

/// ONE BUDGET, NOT TWO. A waiter that registers LATE must not then be given a fresh allowance to
/// wait on the broker lock: `pmtui-codex` measured exit 3 at 7.314s where a permanently blocked
/// join took 3.909s, because joining and waiting were separate loops with separate budgets.
///
/// The waiters file frees part-way through, so this registers late and then waits \u2014 exactly the
/// path that doubled. The assertion is on the TOTAL, which is what a caller experiences.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
#[test]
fn a_late_registration_does_not_restart_the_wait_budget() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let _broker = hold_the_broker_lock(&reg);
    let waiters = agent_manager::lease::broker_waiters_path(&reg);
    let blocked =
        crate::tests::acquire_free_lease(&waiters).expect("the waiters file is free to hold");
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        drop(blocked);
    });
    let pane = FakePane::default();

    let started = std::time::Instant::now();
    let why = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect_err("the broker kept it");
    let took = started.elapsed();
    releaser.join().unwrap();

    assert!(
        why.message().contains("within the wait"),
        "it registered late and then waited: {}",
        why.message()
    );
    // The whole allowance is 40 attempts of 100ms. Two budgets would be ~8s; one is ~4s. The bound
    // is generous enough to survive a loaded machine and still fail the doubled shape.
    assert!(
        took < std::time::Duration::from_millis(6_000),
        "one budget covers the join AND the wait, but this took {took:?}"
    );
}

/// A BROKER LOCK THAT BREAKS MID-WAIT BLAMES THE LOCK, NOT THE HOLDER. codex turned the broker path
/// into a directory with both locks held, released the waiters lock at 250ms, and got exit 3 at
/// 304ms saying the holder "had not handed over within the wait" \u2014 while the remaining attempts
/// could not open the lock at all. The first attempt already had the right wording; every later one
/// now shares it.
#[test]
fn a_broker_lock_that_cannot_be_opened_mid_wait_names_the_lock() {
    let (_d, reg, _root) = with_child(LaunchKind::Job);
    let broker_path = agent_manager::lease::spawn_broker_lock_path(&reg);
    let held = hold_the_broker_lock(&reg);
    // BREAKS MID-WAIT, NOT BEFORE IT. Breaking the path up front returns through the FIRST
    // `try_acquire`, which already had the right wording, so a mutation swallowing the IN-LOOP
    // `Err` left that version of this test green — it proved nothing about the arm it names. The
    // fault has to arrive once the loop is already running.
    let breaker = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        drop(held);
        std::fs::remove_file(&broker_path).ok();
        std::fs::create_dir_all(&broker_path).unwrap();
    });
    let pane = FakePane::default();

    let why = remove(&reg, "kid", &pane_name(&reg, "kid"), &pane).expect_err("refused");
    breaker.join().unwrap();

    assert!(
        why.message().contains("spawn-broker lock")
            && why.message().contains("could not be opened"),
        "it names the lock: {}",
        why.message()
    );
    assert!(
        !why.message().contains("within the wait"),
        "and does not blame a holder that was never the problem: {}",
        why.message()
    );
    assert!(pane.terminated().is_empty(), "and nothing was killed");
}

// ---- forget: the row goes and nothing is claimed about the child ------------------------

/// THE ROW `remove` REFUSES FOR EVER IS THE ONE `forget` EXISTS FOR.
///
/// Same setup as `remove_refuses_a_row_whose_launch_names_another_server`, which is the dead end a
/// user hit on their own fleet: the recorded server had died, its socket was answered by a later
/// process, and every route refused. Forget drops the row and leaves the namesake, the state and
/// the parent's answer alone.
/// → `docs/decisions.md`, "a row is forgotten without a claim about its child".
#[test]
fn forget_drops_the_row_that_another_server_refuses_and_kills_nothing() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| r.projects.push(row("keepme", &root))).unwrap();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Chat,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: Some("am-elsewhere".into()),
            });
        }
    })
    .unwrap();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    let marker = paths.state_dir().join("checkpoint.json");
    std::fs::write(&marker, "{}").unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    // NO PANE OF THAT NAME ON THIS SERVER, which is the user's own case: the recorded server was
    // replaced and nothing here answers to the name. A LIVE namesake here is refused instead, by
    // `forget_refuses_while_a_pane_of_that_name_is_running_whatever_the_row_records`.
    let pane = FakePane::default().on_socket("pm-here");

    // The refusal this row is stuck behind, and it now names the way out.
    let why = super::remove(
        &reg,
        "alpha",
        &session,
        &pane,
        None,
        None,
        super::Broker::Take,
    )
    .expect_err("still refused, because forget is a separate capability and not a relaxed one");
    assert!(why.message().contains("--forget"), "{}", why.message());

    let kept = super::forget(&reg, "alpha", &session, &pane, None, super::Broker::Take)
        .expect("forgotten");

    let left: Vec<String> = Registry::load(&reg)
        .unwrap()
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(left, vec!["keepme".to_string()], "only its own row went");
    assert!(
        pane.terminated().is_empty(),
        "no terminal was ended: {:?}",
        pane.terminated()
    );
    assert!(
        marker.exists(),
        "its state is kept for the person to deal with"
    );
    assert_eq!(kept.state_dir, paths.state_dir(), "and it is named back");
}

/// A STALE CONFIRMATION FORGETS NOTHING, AND THE FIELD IT COMPARES IS THE ROW INSTANCE.
///
/// This compared `launch.request_id` first — the launch re-check `remove` uses as a belt, not the
/// identity every guarded verb compares. The `pmtui` session measured the consequence on macOS: the
/// row's REAL instance token refused, the request id dropped the row, and a chat row with no launch
/// could never match at all. So the row below carries both, set to different values, and the guard
/// must accept the instance and refuse the request id.
/// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
#[test]
fn forget_refuses_a_row_that_is_not_the_instance_the_confirmation_named() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                server: None,
                request_id: "now".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Chat,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: None,
            });
        }
    })
    .unwrap();

    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.instance_id = Some("the-instance".into());
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::default();

    // THE REQUEST ID IS NOT THE INSTANCE, and passing it must refuse rather than drop the row.
    let why = super::forget(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("now"),
        super::Broker::Take,
    )
    .expect_err("the request id is not this row's instance");
    assert!(matches!(why, super::Refusal::Stale(_)), "{why:?}");
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "the row is still there"
    );

    // And the real instance token is accepted.
    super::forget(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("the-instance"),
        super::Broker::Take,
    )
    .expect("the row instance matches");
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}

/// A row nobody has is a terminal refusal, not a silent success: a caller that asked to forget
/// something that was never there has a different problem from one whose forget worked.
#[test]
fn forget_refuses_an_id_no_row_has() {
    let (_d, reg, _root) = fixture();

    let pane = FakePane::default();
    let why = super::forget(&reg, "nope", "pm-nope", &pane, None, super::Broker::Take)
        .expect_err("no such row");

    assert!(!why.is_retryable(), "{}", why.message());
    assert!(why.message().contains("nope"), "{}", why.message());
}

/// THE HOLE THE ATTESTATION GATE LEFT, which is every row whose endpoint cannot be placed.
///
/// The first gate asked `reach_for_removal` whether a kill could be BOUND to the right server, and
/// a live pane whose row records no socket answers `Refuse` — so it fell past the gate and the next
/// pmd start swept it. That is the very row whose `--remove` refusal recommends `--forget`. The
/// `AnotherServer` verdict had the same hole wherever the replacement server held a pane of that
/// name. Found on macOS with real panes by the `pmtui` session.
///
/// `sweep_orphan_loops` kills BY NAME on its own socket, so the gate asks exactly that and nothing
/// about identity bears on it.
/// → `docs/decisions.md`, "a row is forgotten without a claim about its child".
#[test]
fn forget_refuses_while_a_pane_of_that_name_is_running_whatever_the_row_records() {
    let session_of = |reg: &std::path::Path, root: &std::path::Path| {
        let _ = reg;
        agent_manager::tmux::session_name("alpha", root)
    };
    // A launch that records NO socket and NO server: `reach_for_removal` cannot place it.
    for socket in [None, Some("am-elsewhere")] {
        let (_d, reg, root) = fixture();
        Registry::update(&reg, |r| {
            for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
                entry.launch = Some(LaunchRecord {
                    server: None,
                    request_id: "r1".into(),
                    args_hash: "h".into(),
                    state: LaunchState::Started,
                    outcome: None,
                    kind: LaunchKind::Job,
                    branch: None,
                    base_commit: None,
                    land_target: None,
                    socket: socket.map(str::to_string),
                });
            }
        })
        .unwrap();
        let session = session_of(&reg, &root);
        let pane = FakePane::live(&session, "> working").on_socket("pm-here");

        let why = super::forget(&reg, "alpha", &session, &pane, None, super::Broker::Take)
            .expect_err("a live pane of that name is on the socket the sweep would run against");

        assert!(!why.is_retryable(), "{}", why.message());
        assert!(why.message().contains("pm-here"), "{}", why.message());
        // NEITHER VERB MAY SEND A PERSON TO THE OTHER AND BACK, so the way out is named for the
        // case at hand rather than as a bare `--remove` both refusals would bounce between.
        match socket {
            // The row records another server, so the pane here belongs to something else and only
            // a pmtui on that server can remove the row.
            Some(theirs) => assert!(
                why.message().contains("is NOT this row's child") && why.message().contains(theirs),
                "{}",
                why.message()
            ),
            // No server recorded, so a person may vouch that it ran here.
            None => assert!(
                why.message().contains("--launched-on pm-here"),
                "{}",
                why.message()
            ),
        }
        assert_eq!(
            Registry::load(&reg).unwrap().projects.len(),
            1,
            "the row is still there for socket {socket:?}"
        );
    }
}

/// A SOCKET NAME IS AN ADDRESS, SO THE NAME MATCHING IS NOT THE ROW'S SERVER ANSWERING.
///
/// A row recording THIS socket name, whose server process has since been replaced, took the
/// same-server arm and was told to use `--remove` — which refuses on exactly that identity mismatch
/// and recommends `--forget`. The third circle between these two verbs, found by the `pmtui`
/// session the same way as the first two.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn forget_does_not_recommend_remove_when_the_recorded_server_was_replaced() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.launch = Some(LaunchRecord {
                // The server this row ran on, which is NOT the one answering now.
                server: Some("gone:1".into()),
                request_id: "r1".into(),
                args_hash: "h".into(),
                state: LaunchState::Started,
                outcome: None,
                kind: LaunchKind::Job,
                branch: None,
                base_commit: None,
                land_target: None,
                // The same socket NAME this pmtui is on.
                socket: Some("pm-here".into()),
            });
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::live(&session, "> working").on_socket("pm-here");

    let why = super::forget(&reg, "alpha", &session, &pane, None, super::Broker::Take)
        .expect_err("a live pane of that name is here");

    assert!(
        why.message().contains("DIFFERENT server process"),
        "it must not recommend --remove, which refuses on the same mismatch: {}",
        why.message()
    );
    assert!(
        !why.message().contains("--remove"),
        "no verb here can close it while that terminal runs: {}",
        why.message()
    );
}

/// THE GUARD REFUSES BEFORE THE WRITE, AND THE ROW STAYS LISTED.
///
/// The reachable half of the promise: a token the row does not carry refuses, a matching one drops
/// it. The UNREACHABLE half — a row that changes identity between the guard and the write — is
/// `forget_refuses_when_the_row_moves_between_the_guard_and_the_write`.
/// → `docs/decisions.md`, "a row is forgotten without a claim about its child".
#[test]
fn forget_refuses_rather_than_claiming_a_row_it_did_not_drop() {
    let (_d, reg, root) = fixture();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.instance_id = Some("the-instance".into());
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::default();

    // The guard clears, and the row is then a DIFFERENT instance by the time the write runs.
    // Staged by pointing the expectation at a token the row does not carry, which is the same
    // comparison the `retain` makes: the guard is asked first and must be the thing that refuses.
    let why = super::forget(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("a-different-instance"),
        super::Broker::Take,
    )
    .expect_err("the instance does not match");
    assert!(matches!(why, super::Refusal::Stale(_)), "{why:?}");
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "and the row is still listed, which is the half the old code lied about"
    );

    // The matching token still works, so the refusal above is not a blanket one.
    super::forget(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("the-instance"),
        super::Broker::Take,
    )
    .expect("the row instance matches");
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}

/// A GUARD IS ONLY A GUARD UNDER A HELD LOCK.
///
/// An UNGUARDED forget accepts an unlocked lease deliberately: its whole scope is the row, it
/// deletes no file, and refusing would take away a person's only way out on a read-only mount.
/// `--expect-instance` is a different promise — that the row did not change under the
/// confirmation — and nothing can promise that while another writer is unrestrained. A directory at
/// the lock path forces the open to fail, the way `a_removal_refuses_an_unlocked_lease_rather_than_
/// deleting_unserialised` does.
#[test]
fn a_guarded_forget_refuses_an_unlocked_lease_and_an_unguarded_one_does_not() {
    let (_d, reg, root) = fixture();
    std::fs::create_dir_all(agent_manager::lease::write_lock_path(&reg)).unwrap();
    Registry::update(&reg, |r| {
        for entry in r.projects.iter_mut().filter(|entry| entry.id == "alpha") {
            entry.instance_id = Some("the-instance".into());
        }
    })
    .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = FakePane::default();

    let why = super::forget(
        &reg,
        "alpha",
        &session,
        &pane,
        Some("the-instance"),
        super::Broker::Take,
    )
    .expect_err("the instance cannot be held still");
    assert!(why.is_retryable(), "the next attempt opens the lock again");
    assert!(
        why.message().contains("cannot be held still"),
        "{}",
        why.message()
    );
    assert_eq!(Registry::load(&reg).unwrap().projects.len(), 1);

    // UNGUARDED, on the same unlocked lease, still works: that is the deliberate asymmetry.
    super::forget(&reg, "alpha", &session, &pane, None, super::Broker::Take)
        .expect("an unguarded forget does not need the lock");
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}

/// A ROW THAT WENT AWAY UNDER AN UNLOCKED LEASE IS NOT REPORTED AS DROPPED.
///
/// The `retain` performing the drop returns `()`, so the first version ran it and answered `Ok`
/// whatever it did. `pmtui-codex` found that by reading the merged code.
///
/// WHERE THE GAP ACTUALLY IS, which took a failed attempt to find: while the write lease is HELD,
/// no other writer can move the row, so the guard and the write always agree — staging it through a
/// second `Registry::update` deadlocks against forget's own lease, which is the product being right.
/// The gap is the UNLOCKED lease that an unguarded forget accepts on purpose. There the row can go
/// between the read and the write, and "forgotten" would be a claim about a row this call never
/// touched.
///
/// Staged through the probe, the one call `forget` makes between its read and its write, so the
/// writer lands exactly where a real one would.
#[test]
fn forget_refuses_when_the_row_goes_away_under_an_unlocked_lease() {
    let (_d, reg, root) = fixture();
    // A directory at the lock path makes the open fail, so the lease is unlocked — the same device
    // `a_removal_refuses_an_unlocked_lease_rather_than_deleting_unserialised` uses.
    std::fs::create_dir_all(agent_manager::lease::write_lock_path(&reg)).unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let moved = reg.clone();
    let pane = FakePane::default().while_probing(move || {
        // Another writer drops the row first. Unserialised, which is what an unlocked lease allows.
        let mut r = Registry::load(&moved).unwrap();
        r.projects.retain(|p| p.id != "alpha");
        r.save(&moved).unwrap();
    });

    let why = super::forget(&reg, "alpha", &session, &pane, None, super::Broker::Take)
        .expect_err("this call dropped nothing");

    assert!(matches!(why, super::Refusal::Stale(_)), "{why:?}");
    assert!(
        why.message()
            .contains("no longer the one this was deciding about"),
        "{}",
        why.message()
    );
}
