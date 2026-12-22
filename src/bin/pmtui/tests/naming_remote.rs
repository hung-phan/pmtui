//! Remote verbs, the armed auto-open, spawned children and the pending-action finishers name a
//! session by its label. Every row here has a label that differs from its id.

use agent_manager::registry::{
    Engine, LaunchKind, LaunchRecord, LaunchState, Mode, ProjectEntry, Registry,
};
use agent_manager::remote::fleet::parse_listing;
use agent_manager::remote::view::remote_view;
use agent_manager::remote::{RemoteFleet, RemoteHost};
use agent_manager::state::ProjectPaths;

use crate::mode::UiMode;

const LABEL: &str = "Release Gate";

fn assert_named(status: &str, id: &str) {
    assert!(status.contains(LABEL), "names the label: {status}");
    assert!(!status.contains(id), "hides the id: {status}");
}

fn stub_ssh(dir: &std::path::Path, stdout: &str, code: i32) -> String {
    let path = dir.join("ssh");
    std::fs::write(
        &path,
        format!("#!/bin/sh\ncat <<'STUBEOF'\n{stdout}\nSTUBEOF\nexit {code}\n"),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    path.display().to_string()
}

/// One remote row `needs-review` labelled [`LABEL`] on `devbox`, answering through `stub`.
fn remote_app(stub: &str) -> crate::app::App {
    let doc = r#"{"registry":"/r","sessions":[
      {"id":"needs-review","name":"needs-review","root":"/w/r","engine":"claude","job":false,
       "enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,
       "next_action":"","working_confirmed":false,"attached":false,"live":false,"self":false}]}"#;
    let summary = parse_listing(doc).unwrap().remove(0);
    let mut v = remote_view("devbox", &summary);
    v.host = Some("devbox".into());
    v.display_name = Some(LABEL.into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub.to_string(),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary]);
    app
}

fn target() -> crate::send::SendTarget {
    crate::send::SendTarget {
        id: "needs-review".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/r"),
        session: "pm-r-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    }
}

#[test]
fn a_far_hosts_detail_is_renamed_to_the_label() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(
        d.path(),
        r#"{"command":"session","verb":"pause","id":"needs-review","state":"done","changed":true,"detail":"needs-review: paused"}"#,
        0,
    );
    let mut app = remote_app(&stub);
    assert!(app.delegate_if_remote(&["--pause"]).is_remote());
    assert_eq!(app.status, "Release Gate: paused");
}

#[test]
fn a_delivered_remote_message_is_named_by_label() {
    let d = tempfile::tempdir().unwrap();
    let ok = stub_ssh(
        d.path(),
        r#"{"command":"session","verb":"message","id":"needs-review","state":"done","changed":true,"detail":"needs-review: sent"}"#,
        0,
    );
    let reply = remote_app(&ok)
        .deliver_remote(&target(), "hi")
        .unwrap()
        .unwrap();
    assert_named(&reply, "needs-review");

    let quiet = tempfile::tempdir().unwrap();
    let silent = stub_ssh(quiet.path(), "", 0);
    let reply = remote_app(&silent)
        .deliver_remote(&target(), "hi")
        .unwrap()
        .unwrap();
    assert_named(&reply, "needs-review");
}

#[test]
fn a_refused_remote_message_is_named_by_label() {
    let d = tempfile::tempdir().unwrap();
    let busy = stub_ssh(
        d.path(),
        r#"{"command":"session","verb":"message","id":"needs-review","state":"busy","changed":false,"detail":"needs-review: a human is attached"}"#,
        3,
    );
    let why = remote_app(&busy)
        .deliver_remote(&target(), "hi")
        .expect_err("refused");
    assert_named(&format!("{why:#}"), "needs-review");
}

#[test]
fn a_detach_names_the_label_and_a_gone_row_keeps_its_id() {
    let mut v = super::agent_loop_view("needs-review");
    v.display_name = Some(LABEL.into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    crate::finish_pending_attach(&mut app, "needs-review", Some(Ok(())));
    assert_named(&app.status, "needs-review");
    crate::finish_pending_attach(&mut app, "needs-review", None);
    assert!(app.status.contains("needs-review"), "{}", app.status);
}

#[test]
fn a_chat_return_names_the_label() {
    let mut v = super::agent_loop_view("needs-review");
    v.display_name = Some(LABEL.into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    crate::finish_pending_chat(&mut app, "needs-review", Ok(true));
    assert_named(&app.status, "needs-review");
}

#[test]
fn an_armed_auto_open_that_gives_up_names_the_label() {
    let mut v = super::agent_loop_view("needs-review");
    v.display_name = Some(LABEL.into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.pending_first_chat = Some("needs-review".into());
    app.armed_drains_left = Some(1);
    app.tick_armed_bound("needs-review");
    assert_named(&app.status, "needs-review");
}

#[test]
fn a_retired_child_is_named_by_label() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    let root = dir.path().join("kid");
    let mut reg = Registry::default();
    reg.projects.push(ProjectEntry {
        id: "kid".into(),
        display_name: Some(LABEL.into()),
        root: root.clone(),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(Engine::Claude),
        worker_model: None,
        initial_prompt: Some("do the thing".into()),
        task_title: Some("the thing".into()),
        forked_from: None,
        spawned_by: Some("parent".into()),
        launch: Some(LaunchRecord {
            // The server PROCESS its launch ran on, which is what licenses the prune below.
            server: Some(crate::tests::FAKE_SERVER.into()),
            request_id: "550e8400-e29b-41d4-a716-446655440000".into(),
            args_hash: "h".into(),
            state: LaunchState::Started,
            outcome: Some(agent_manager::registry::SpawnOutcome::Ready),
            kind: LaunchKind::Job,
            branch: None,
            base_commit: None,
            land_target: None,
            // The server this dashboard is on, as `launch_child` records with the attempt.
            socket: Some("pm-test".into()),
        }),
        conversation_id: None,
        cadence_s: None,
    });
    reg.save(&registry).unwrap();
    let paths = ProjectPaths::for_session(&root, "kid");
    std::fs::create_dir_all(paths.job_log().parent().unwrap()).unwrap();
    std::fs::write(
        paths.job_log(),
        r#"{"type":"result","subtype":"success","result":"prose","structured_output":{"outcome":"done","summary":"tidied"}}"#,
    )
    .unwrap();
    std::fs::write(paths.job_done_signal(), "0").unwrap();

    let mut v = super::agent_loop_view("kid");
    v.display_name = Some(LABEL.into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.registry_path = registry.clone();
    app.retire_finished_jobs(&Registry::load(&registry).unwrap());
    assert!(app.status.starts_with("retired "), "{}", app.status);
    assert_named(&app.status, "kid");
}
