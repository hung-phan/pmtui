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
        instance: None,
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
    assert!(app.dispatch_if_remote(&["--pause"]).is_remote());
    app.drain_sent_writes();
    assert_eq!(app.status, "Release Gate on devbox: paused");
}

#[test]
fn a_delivered_remote_message_is_named_by_label() {
    let d = tempfile::tempdir().unwrap();
    let ok = stub_ssh(
        d.path(),
        r#"{"command":"session","verb":"message","id":"needs-review","state":"done","changed":true,"detail":"needs-review: sent"}"#,
        0,
    );
    // The send is DISPATCHED and its answer arrives through the drain; these fixtures run the job
    // inline, so one drain collects it.
    let mut app = remote_app(&ok);
    app.deliver_remote(&target(), "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert_named(&app.status, "needs-review");

    let quiet = tempfile::tempdir().unwrap();
    let silent = stub_ssh(quiet.path(), "", 0);
    let mut app = remote_app(&silent);
    app.deliver_remote(&target(), "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert_named(&app.status, "needs-review");
}

/// A FAR DETAIL IS NEVER TRIMMED OF ITS OWN PROSE, whatever the row is called.
///
/// `with_row_named` must name the row in a detail that names none, and `describe`'s `"<id>: "` is
/// the only prefix it may remove. A first cut stripped ANY leading id, and `pmtui-codex` measured
/// what that does to a row whose id is `no`: "no agent running — press Enter to open one" came out
/// as "agent running — press Enter to open one". A word-boundary test does not save it, because
/// "no" is a whole leading word.
#[test]
fn a_far_detail_keeps_its_own_words_even_when_the_id_is_one_of_them() {
    use crate::app::naming::with_row_named;

    // The one removable prefix, and nothing else.
    assert_eq!(with_row_named("alpha: sent", "alpha", "Gate"), "Gate: sent");
    assert_eq!(
        with_row_named("alpha was already paused", "alpha", "Gate"),
        "Gate was already paused"
    );

    // THE MEASURED CASE: the id is the detail's first word, and the detail is not about the row.
    assert_eq!(
        with_row_named("no agent running — press Enter to open one", "no", "Gate"),
        "Gate: no agent running — press Enter to open one"
    );
    // And a detail that names no row at all is named, not rewritten.
    assert_eq!(
        with_row_named("attached there — type it in that pane", "alpha", "Gate"),
        "Gate: attached there — type it in that pane"
    );
    // A prefix that is not a whole structural one is left alone.
    assert_eq!(
        with_row_named("alphabetical order", "alpha", "Gate"),
        "Gate: alphabetical order"
    );
}

/// TWO ROWS WEARING ONE LABEL ARE STILL TOLD APART, and only then is the id shown.
///
/// Chrome names the label and not the id, which is why every other test here asserts the id is
/// ABSENT. But a send's answer is sometimes the only record it leaves, and a far refusal such as
/// "attached there — type it in that pane" names no row at all — so two rows sharing a label
/// produced one identical sentence and `record_status` dropped the second. Found by `pmtui-codex`.
/// The id appears ONLY in that case, which is the only case where the label cannot stand alone.
#[test]
fn two_rows_sharing_a_label_are_each_identified_and_a_lone_row_is_not() {
    let d = tempfile::tempdir().unwrap();
    let busy = stub_ssh(
        d.path(),
        r#"{"command":"session","verb":"message","id":"needs-review","state":"busy","changed":false,"detail":"attached there \u2014 type it in that pane"}"#,
        3,
    );

    // ONE row with this label: the label stands alone, exactly as every other surface words it.
    let mut app = remote_app(&busy);
    app.deliver_remote(&target(), "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert!(app.status.contains(LABEL), "{}", app.status);
    assert!(
        !app.status.contains("needs-review"),
        "a lone row hides its id: {}",
        app.status
    );

    // A SECOND row wearing the same label. Now neither can be named by the label alone.
    let mut app = remote_app(&busy);
    let mut twin = app.projects[0].clone();
    twin.id = "needs-review-2".into();
    app.projects.push(twin);
    app.deliver_remote(&target(), "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert!(app.status.contains(LABEL), "{}", app.status);
    assert!(
        app.status.contains("needs-review"),
        "an ambiguous label carries its id: {}",
        app.status
    );
}

#[test]
fn a_refused_remote_message_is_named_by_label() {
    let d = tempfile::tempdir().unwrap();
    let busy = stub_ssh(
        d.path(),
        r#"{"command":"session","verb":"message","id":"needs-review","state":"busy","changed":false,"detail":"needs-review: a human is attached"}"#,
        3,
    );
    let mut app = remote_app(&busy);
    app.deliver_remote(&target(), "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert_named(&app.status, "needs-review");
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
        instance_id: None,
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
