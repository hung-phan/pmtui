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
