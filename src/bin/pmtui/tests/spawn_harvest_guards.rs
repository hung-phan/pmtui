//! THE BEST-EFFORT GUARDS. Each of these runs after a job's outcome is already recorded, so a
//! registry it cannot read must leave the harvest alone rather than fail it — the receipt is the
//! durable answer and this half only decides whether a human can pick the conversation up.
//!
//! In-module, so the private methods are reachable without widening them for a test.

use agent_manager::registry::{
    Engine, LaunchKind, LaunchRecord, LaunchState, Mode, ProjectEntry, Registry,
};

use crate::mode::UiMode;

/// A spawned child of `mum`, in `root`.
fn child(root: &std::path::Path, engine: Engine) -> ProjectEntry {
    ProjectEntry {
        instance_id: None,
        id: "kid".into(),
        display_name: None,
        root: root.to_path_buf(),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(engine),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: Some("mum".into()),
        launch: Some(LaunchRecord {
            server: None,
            request_id: "11111111-2222-3333-4444-555555555555".into(),
            args_hash: "h".into(),
            state: LaunchState::Started,
            outcome: None,
            kind: LaunchKind::Job,
            branch: None,
            base_commit: None,
            land_target: None,
            socket: None,
        }),
        conversation_id: None,
        cadence_s: None,
    }
}

/// A CORRUPT REGISTRY STOPS EACH GUARD WITHOUT TOUCHING IT. Reading it as empty and saving would
/// replace every row with nothing, which is the one outcome worse than a missed thread id.
#[test]
fn every_guard_leaves_an_unreadable_registry_alone() {
    let dir = tempfile::tempdir().unwrap();
    let reg = dir.path().join("registry.json");
    std::fs::write(&reg, "{not json").unwrap();
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.registry_path = reg.clone();
    let row = child(dir.path(), Engine::Codex);

    // A codex thread id IS on the pane log, so only the registry read can stop the pin.
    let paths = crate::seed::entry_state_paths(&row);
    std::fs::create_dir_all(paths.job_log().parent().unwrap()).unwrap();
    std::fs::write(
        paths.job_log(),
        "{\"type\":\"thread.started\",\"thread_id\":\"0199aaaa-bbbb-cccc-dddd-eeeeeeeeeeee\"}\n",
    )
    .unwrap();

    app.pin_codex_thread(&row);
    app.write_cancel_receipt(&row, "stopped");
    assert_eq!(app.parent_requests_dir(&row), None);
    app.disable_row("kid");

    assert_eq!(
        std::fs::read_to_string(&reg).unwrap(),
        "{not json",
        "nothing was written over it"
    );
}

/// A RECEIPT THAT WILL NOT WRITE IS LOGGED, not swallowed: the parent is left polling and the
/// human needs the reason in the status log.
#[test]
fn a_receipt_that_cannot_be_written_is_logged() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    let mut mum = child(&root, Engine::Claude);
    mum.id = "mum".into();
    mum.spawned_by = None;
    mum.launch = None;
    reg.projects.push(mum);
    let row = child(&root, Engine::Claude);
    reg.projects.push(row.clone());
    reg.save(&reg_path).unwrap();

    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.registry_path = reg_path;
    // The parent's `spawn-requests/` was never made, so the write fails with a reason.
    app.write_cancel_receipt(&row, "stopped by a human");
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(log.contains("spawn:"), "the reason reached the log: {log}");
}

/// The thread id is pinned onto the row, and a row that already names a conversation is left
/// alone — a second pin would overwrite the id the launch chose.
#[test]
fn a_pin_writes_once_and_never_over_an_existing_id() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    let row = child(&root, Engine::Codex);
    reg.projects.push(row.clone());
    reg.save(&reg_path).unwrap();

    let paths = crate::seed::entry_state_paths(&row);
    std::fs::create_dir_all(paths.job_log().parent().unwrap()).unwrap();
    std::fs::write(
        paths.job_log(),
        "{\"type\":\"thread.started\",\"thread_id\":\"0199aaaa-bbbb-cccc-dddd-eeeeeeeeeeee\"}\n",
    )
    .unwrap();

    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.registry_path = reg_path.clone();
    app.pin_codex_thread(&row);
    assert_eq!(
        Registry::load(&reg_path).unwrap().projects[0]
            .conversation_id
            .as_deref(),
        Some("0199aaaa-bbbb-cccc-dddd-eeeeeeeeeeee")
    );

    // A row that already names one is a no-op, whatever the log says.
    let mut named = row.clone();
    named.conversation_id = Some("keep-me".into());
    app.pin_codex_thread(&named);
    assert_eq!(
        Registry::load(&reg_path).unwrap().projects[0]
            .conversation_id
            .as_deref(),
        Some("0199aaaa-bbbb-cccc-dddd-eeeeeeeeeeee"),
        "the stored id was not replaced"
    );
}

/// A finished job's row is paused, so nothing tries to drive what is already over.
#[test]
fn disabling_a_finished_row_flips_only_its_own_switch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(child(&root, Engine::Claude));
    let mut other = child(&root, Engine::Claude);
    other.id = "sibling".into();
    reg.projects.push(other);
    reg.save(&reg_path).unwrap();

    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.registry_path = reg_path.clone();
    app.disable_row("kid");
    let reg = Registry::load(&reg_path).unwrap();
    assert!(!reg.projects[0].enabled);
    assert!(reg.projects[1].enabled, "the sibling kept driving");

    // A row that is not there is not an error: the outcome is already in the receipt.
    app.disable_row("ghost");
}

/// A scheduled row whose directory cannot be read still knows a RECORDED endpoint; without one the
/// question is unanswered, never `Unknown`, which a writer would record as an empty socket.
#[test]
fn an_endpoint_lookup_fails_when_only_an_unreadable_directory_could_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.registry_path = dir.path().join("registry.json");
    let reg = Registry::default();
    let mut row = child(dir.path(), Engine::Claude);
    row.spawned_by = None;
    row.launch.as_mut().unwrap().socket = None;

    assert!(app.try_launch_endpoint(&reg, &row).is_err());

    row.launch.as_mut().unwrap().socket = Some("am-other".into());
    assert_eq!(
        app.try_launch_endpoint(&reg, &row).unwrap().socket(),
        Some("am-other")
    );
}
