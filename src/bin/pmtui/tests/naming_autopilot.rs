//! `m`, `c`, `e`/`w` and `s` status lines name a session by its label, not its id.

use super::*;

const ID: &str = "needs-review";
const LABEL: &str = "Release Gate";

/// An agent-loop row `needs-review` drawn as `Release Gate`.
fn labelled(dir: &Path) -> (PathBuf, PathBuf) {
    let (reg_path, root) = reg_with_agent_loop(dir, ID);
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].display_name = Some(LABEL.into());
    reg.save(&reg_path).unwrap();
    (reg_path, root)
}

fn assert_named(status: &str) {
    assert!(
        status.contains(LABEL),
        "status must name the label: {status}"
    );
    assert!(
        !status.contains(ID),
        "status must not name the id: {status}"
    );
}

#[test]
fn turning_autopilot_on_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = labelled(dir.path());
    let _held = hold_current_daemon(&reg_path, "pm-test");
    let mut app = loop_app(&reg_path);
    let status = app.turn_autopilot_on(ID);
    assert!(status.contains("→ Autopilot"), "{status}");
    assert_named(&status);
}

#[test]
fn m_back_to_standard_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = labelled(dir.path());
    set_tier(&ProjectPaths::for_session(&root, ID), Tier::Autopilot);
    let mut app = loop_app(&reg_path);
    app.cycle_tier();
    assert!(app.status.contains("autopilot off"), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn c_on_standard_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = labelled(dir.path());
    let mut app = loop_app(&reg_path);
    app.begin_cadence_edit();
    assert!(
        app.status.contains("only applies on autopilot"),
        "{}",
        app.status
    );
    assert_named(&app.status);
}

#[test]
fn a_cadence_save_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = labelled(dir.path());
    let mut app = loop_app(&reg_path);
    app.mode = UiMode::EditingCadence {
        host: None,
        root,
        id: ID.into(),
        current: 300,
        input: Field::from("10m"),
        then_autopilot: false,
    };
    app.submit_cadence_edit();
    assert!(app.status.contains("checks in every"), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn a_worker_model_pick_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = labelled(dir.path());
    let mut app = loop_app(&reg_path);
    app.mode = UiMode::ModelPicker {
        target: PickTarget::Worker,
        id: ID.into(),
        stage: PickStage::Model,
        engine: Engine::Claude,
        cursor: 0,
        stored_model: None,
    };
    app.commit_model_pick();
    assert!(app.status.contains("worker model"), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn a_parked_draft_names_the_row_on_its_own_host() {
    // A local namesake under another label: the draft's host picks which label is named.
    let mut local = agent_loop_view(ID);
    local.display_name = Some("Local Twin".into());
    let mut far = agent_loop_view(ID);
    far.host = Some("devbox".into());
    far.display_name = Some(LABEL.into());
    let mut app = app_with(vec![local, far], UiMode::Normal);
    app.mode = UiMode::Sending {
        target: SendTarget {
            instance: None,
            id: ID.into(),
            host: Some("devbox".into()),
            root: PathBuf::from("/tmp"),
            session: "pm-x".into(),
            agent_loop: true,
            driven: false,
            in_chat: false,
            engine: Some(Engine::Claude),
        },
        input: msg_buf("half a thought"),
    };
    app.park_send_draft();
    assert!(app.status.starts_with("draft saved for"), "{}", app.status);
    assert_named(&app.status);
    assert!(!app.status.contains("Local Twin"), "{}", app.status);
}

#[test]
fn a_local_send_receipt_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut v = agent_loop_view(ID);
    v.display_name = Some(LABEL.into());
    let mut app = app_with(vec![v], UiMode::Normal);
    app.agent_tmux = Box::new(FakePane::live("pm-x", IDLE_CLAUDE_PANE));
    app.mode = UiMode::Sending {
        target: SendTarget {
            instance: None,
            id: ID.into(),
            host: None,
            root: dir.path().to_path_buf(),
            session: "pm-x".into(),
            agent_loop: false,
            driven: false,
            in_chat: false,
            engine: Some(Engine::Claude),
        },
        input: msg_buf("hello"),
    };
    app.submit_send();
    assert!(app.status.starts_with("sent → "), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn s_on_an_unanswered_far_row_names_the_label() {
    let mut far = agent_loop_view(ID);
    far.host = Some("devbox".into());
    far.display_name = Some(LABEL.into());
    let mut app = app_with(vec![far], UiMode::Normal);
    app.begin_send();
    assert!(
        app.status.contains("has not answered yet"),
        "{}",
        app.status
    );
    assert_named(&app.status);
}
