//! A remote row refuses what belongs to the host that owns it, and says where to go.

use agent_manager::remote::fleet::parse_listing;
use agent_manager::remote::view::remote_view;
use agent_manager::view::SessionSummary;

use super::{is_remote, refusal};

fn summary() -> SessionSummary {
    let doc = r#"{"registry":"/r","sessions":[
      {"id":"alpha","name":"alpha","root":"/w/alpha","engine":"claude","job":false,
       "enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,
       "next_action":"","working_confirmed":false,"attached":false,"live":true,"self":false}]}"#;
    parse_listing(doc).unwrap().remove(0)
}

/// A LOCAL ROW IS NEVER REFUSED — the gate must be invisible on the common path.
#[test]
fn a_local_row_is_not_refused() {
    let mut v = remote_view("devbox", &summary());
    v.host = None;
    assert!(!is_remote(&v));
    assert_eq!(refusal(&v, "pausing a session"), None);
}

#[test]
fn a_remote_row_is_refused_and_named() {
    let v = remote_view("devbox", &summary());
    assert!(is_remote(&v));
    let msg = refusal(&v, "closing a session").expect("a remote row refuses");
    assert!(msg.contains("closing a session"), "names the action: {msg}");
    assert!(msg.contains("devbox"), "names the host: {msg}");
    assert!(msg.contains("alpha"), "names the session: {msg}");
}

/// The refusal must say what DOES work, because a message that only says no teaches nothing.
#[test]
fn the_refusal_points_at_the_way_in() {
    let v = remote_view("devbox", &summary());
    let msg = refusal(&v, "the autonomy dial").unwrap();
    assert!(
        msg.contains("Enter"),
        "offers the attach that does work: {msg}"
    );
}

// ---- the version-skew reader, which is how an old host is recognised -------------------

use super::parse_remote_result;

/// A NEW host's document yields its detail line.
#[test]
fn a_session_document_yields_its_detail() {
    let doc = r#"{"command":"session","verb":"pause","id":"a","state":"done",
                  "changed":true,"detail":"a: paused"}"#;
    assert_eq!(parse_remote_result(doc).as_deref(), Some("a: paused"));
}

/// AN OLD HOST IS RECOGNISED BY THE ABSENCE OF THE FIELD, never by its error wording. These are
/// the three shapes an older pmtui actually produces: the spawn-shaped usage document, the plain
/// stderr line, and nothing at all.
#[test]
fn anything_without_the_command_field_is_an_old_host() {
    for stdout in [
        // The spawn-shaped document pmtui 0.2.6 prints for `session … --json`, measured.
        r#"{"schema_version":1,"request_id":null,"state":"usage_error","receipt":null,
            "error":{"code":"invalid_argument","message":"unknown argument \"session\""}}"#,
        // A different command's document, which must not be mistaken for ours.
        r#"{"command":"message","detail":"delivered"}"#,
        "pmtui: unknown argument \"session\"",
        "",
        "   ",
    ] {
        assert_eq!(parse_remote_result(stdout), None, "{stdout:?}");
    }
}

/// A document missing `detail` is not a usable answer either.
#[test]
fn a_document_without_a_detail_is_not_an_answer() {
    assert_eq!(parse_remote_result(r#"{"command":"session"}"#), None);
}

/// Surrounding whitespace is tolerated: ssh output arrives with a trailing newline.
#[test]
fn trailing_newlines_are_tolerated() {
    let doc = "\n  {\"command\":\"session\",\"detail\":\"ok\"}  \n";
    assert_eq!(parse_remote_result(doc).as_deref(), Some("ok"));
}

// ---- the App-facing half: the gate, the refusals, and the delegation ------------------

use agent_manager::remote::{RemoteFleet, RemoteHost};

use crate::mode::UiMode;

/// An App holding one UNREACHABLE host and one row on it. `.invalid` is reserved by RFC 2606, so
/// every ssh attempt fails fast with no network dependency.
fn app_on_host(label: &str) -> crate::app::App {
    let mut v = remote_view(label, &summary());
    v.host = Some(label.to_string());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::spawn(vec![RemoteHost {
        ssh: "a-delegation-host.invalid".into(),
        label: Some(label.to_string()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "ssh".into(),
    }]);
    app
}

/// A LOCAL row passes straight through both gates — the common path must be invisible.
#[test]
fn a_local_row_is_neither_refused_nor_delegated() {
    let mut v = remote_view("devbox", &summary());
    v.host = None;
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let before = app.status.clone();
    assert!(!app.refuse_if_remote("pausing a session"));
    assert!(!app.delegate_if_remote(&["--pause"]));
    assert_eq!(app.status, before, "neither gate said anything");
}

/// Nothing selected is NOT refused here: each verb has its own better message for that.
#[test]
fn nothing_selected_is_not_a_remote_refusal() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    assert!(!app.refuse_if_remote("pausing a session"));
    assert!(!app.delegate_if_remote(&["--pause"]));
}

/// A host the row names but the config no longer has is reported, not silently ignored.
#[test]
fn a_row_whose_host_vanished_from_the_config_says_so() {
    let mut v = remote_view("goneaway", &summary());
    v.host = Some("goneaway".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    assert!(app.delegate_if_remote(&["--pause"]), "it was handled here");
    assert!(
        app.status.contains("no longer configured"),
        "{:?}",
        app.status
    );
}

/// BEFORE THE FIRST POLL ANSWERS there is no registry path to pass, so the verb is not sent with
/// a guessed one — the far host may not use the default registry.
#[test]
fn a_host_that_has_not_answered_yet_is_not_guessed_at() {
    let mut app = app_on_host("devbox");
    assert!(app.delegate_if_remote(&["--pause"]));
    assert!(
        app.status.contains("has not answered yet"),
        "{:?}",
        app.status
    );
}

/// The gate's message names the action, the host and the session, and offers the way in.
#[test]
fn the_refusal_text_is_actionable() {
    let mut app = app_on_host("devbox");
    assert!(app.refuse_if_remote("closing a session"));
    for part in ["closing a session", "devbox", "Enter"] {
        assert!(
            app.status.contains(part),
            "{part:?} missing: {:?}",
            app.status
        );
    }
}

/// `Enter` on a remote row QUEUES an ssh attach rather than touching local tmux — and before the
/// first poll it cannot, because the tmux session name needs the far project root.
#[test]
fn an_attach_is_queued_only_once_the_root_is_known() {
    let mut app = app_on_host("devbox");
    app.attach_remote();
    assert!(app.pending_remote_attach.is_none(), "no root yet");
    assert!(app.status.contains("has not answered yet"));
}

/// `Settings → Remote hosts` opens a field; an EMPTY target adds nothing.
#[test]
fn adding_an_empty_host_adds_nothing() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.begin_add_host();
    assert!(matches!(app.mode, UiMode::AddingHost { .. }));
    app.submit_add_host();
    assert!(matches!(app.mode, UiMode::Normal), "the field closed");
    assert!(app.remote.is_empty());
    assert!(app.status.contains("nothing added"), "{:?}", app.status);
}

/// A duplicate target is refused rather than polled twice.
#[test]
fn adding_a_host_twice_is_refused() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.remote = RemoteFleet::spawn(vec![RemoteHost::new("dup.invalid")]);
    app.begin_add_host();
    if let UiMode::AddingHost { input } = &mut app.mode {
        for c in "dup.invalid".chars() {
            input.insert(c);
        }
    }
    app.submit_add_host();
    assert!(app.status.contains("already a host"), "{:?}", app.status);
    assert_eq!(app.remote.hosts().len(), 1);
}

/// With NO hosts, the update row says so instead of queueing a run that would touch nothing.
#[test]
fn updating_with_no_hosts_configured_is_refused() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.request_remote_updates();
    assert!(app.pending_remote_update.is_none());
    assert!(app.status.contains("no remote hosts"), "{:?}", app.status);
}

/// With a host, it queues ONE installer run per host, each carrying that host's ssh command.
#[test]
fn updating_queues_one_run_per_host() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.remote = RemoteFleet::spawn(vec![
        RemoteHost::new("one.invalid"),
        RemoteHost::new("two.invalid"),
    ]);
    app.request_remote_updates();
    let queued = app.pending_remote_update.expect("queued");
    assert_eq!(queued.runs.len(), 2);
    assert_eq!(queued.runs[0].0, "one.invalid");
    assert!(
        queued.runs[0].1.last().unwrap().contains("--if-newer"),
        "the installer is idempotent: {:?}",
        queued.runs[0].1
    );
}

// ---- the ssh paths, driven through a stub ssh ------------------------------------------

/// A stub `ssh` that ignores its arguments and prints `stdout`, exiting with `code`.
///
/// `RemoteHost::ssh_bin` exists for this: the same seam `ScriptedTmux` uses for `tmux`, so the
/// delegation, the skew branch and the refusal arms are reachable with no host and no network.
fn stub_ssh(dir: &std::path::Path, name: &str, stdout: &str, code: i32) -> String {
    let path = dir.join(name);
    std::fs::write(
        &path,
        format!("#!/bin/sh\ncat <<'STUBEOF'\n{stdout}\nSTUBEOF\nexit {code}\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path.display().to_string()
}

/// An App with one remote row whose host answers through `stub`, and whose snapshot already
/// carries a registry path so the "has not answered yet" guard is past.
fn app_with_answering_host(stub: &str, registry: &str) -> (crate::app::App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub.to_string(),
    };
    app.remote = RemoteFleet::spawn(vec![host.clone()]);
    // The sessions too: the attach path needs the far project ROOT to compute the tmux name.
    app.remote
        .seed_for_test(&host.ssh, registry, vec![summary()]);
    (app, dir)
}

/// THE HAPPY PATH. A `done` document is reported as its own detail line.
#[test]
fn a_delegated_verb_reports_the_hosts_own_answer() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(
        d.path(),
        "ssh-ok",
        r#"{"command":"session","verb":"pause","id":"alpha","state":"done","changed":true,"detail":"alpha: paused"}"#,
        0,
    );
    let (mut app, _k) = app_with_answering_host(&stub, "/home/me/.config/pmd/registry.json");
    assert!(app.delegate_if_remote(&["--pause"]));
    assert_eq!(app.status, "alpha: paused");
}

/// A REFUSAL IS NOT A SUCCESS. The far host's nonzero exit must surface, not read as done.
#[test]
fn a_delegated_verb_surfaces_a_refusal() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(
        d.path(),
        "ssh-busy",
        r#"{"command":"session","verb":"pause","id":"alpha","state":"busy","changed":false,"detail":"another process is writing"}"#,
        3,
    );
    let (mut app, _k) = app_with_answering_host(&stub, "/r/registry.json");
    assert!(app.delegate_if_remote(&["--pause"]));
    assert!(
        app.status.contains("another process is writing"),
        "{:?}",
        app.status
    );
}

/// AN OLD HOST is recognised by the absent `command` field, whatever it printed.
#[test]
fn an_old_host_is_told_to_update() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(
        d.path(),
        "ssh-old",
        "pmtui: unknown argument \"session\"",
        2,
    );
    let (mut app, _k) = app_with_answering_host(&stub, "/r/registry.json");
    assert!(app.delegate_if_remote(&["--pause"]));
    assert!(
        app.status.contains("needs a pmtui update"),
        "{:?}",
        app.status
    );
}

/// An ssh that cannot even run is reported as unreachable, not as a refusal.
#[test]
fn an_unrunnable_ssh_is_reported() {
    let (mut app, _k) = app_with_answering_host("/definitely/not/an/ssh", "/r/registry.json");
    assert!(app.delegate_if_remote(&["--pause"]));
    assert!(app.status.contains("could not reach"), "{:?}", app.status);
}

/// `Enter` queues an ssh attach once the root is known, naming the computed tmux session.
#[test]
fn an_attach_is_queued_with_the_computed_session_name() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(d.path(), "ssh-attach", "", 0);
    let (mut app, _k) = app_with_answering_host(&stub, "/r/registry.json");
    app.attach_remote();
    let queued = app.pending_remote_attach.expect("queued");
    assert_eq!(queued.label, "alpha");
    let joined = queued.argv.join(" ");
    assert!(joined.contains("attach-session"), "{joined}");
    assert!(joined.contains("pm-alpha-"), "the computed name: {joined}");
}

/// A MESSAGE is delivered by the owning host, and a 0 exit reports its detail.
#[test]
fn a_remote_message_is_delivered_by_its_host() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(
        d.path(),
        "ssh-msg",
        r#"{"command":"session","verb":"message","id":"alpha","state":"done","changed":true,"detail":"alpha: sent"}"#,
        0,
    );
    let (mut app, _k) = app_with_answering_host(&stub, "/r/registry.json");
    let target = crate::send::SendTarget {
        id: "alpha".into(),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    let reply = app
        .deliver_remote(&target, "hello")
        .expect("the stub answered")
        .expect("a remote target");
    assert_eq!(reply, "alpha: sent");
}

/// A LOCAL target returns `None`, so the caller writes to the pane itself.
#[test]
fn a_local_target_is_not_delegated() {
    let mut v = remote_view("devbox", &summary());
    v.host = None;
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let target = crate::send::SendTarget {
        id: "alpha".into(),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    assert_eq!(app.deliver_remote(&target, "hi").unwrap(), None);
}
