//! A remote row refuses what belongs to the host that owns it, and says where to go.

use agent_manager::remote::fleet::parse_listing;
use agent_manager::remote::view::remote_view;
use agent_manager::view::SessionSummary;

use super::{is_remote, refusal};

fn summary() -> SessionSummary {
    let doc = r#"{"registry":"/r","sessions":[
      {"id":"alpha","name":"alpha","root":"/w/alpha","engine":"claude","job":false,
       "enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,
       "next_action":"","working_confirmed":false,"attached":false,"live":false,"self":false}]}"#;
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
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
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
    assert!(!app.dispatch_if_remote(&["--pause"]).is_remote());
    assert_eq!(app.status, before, "neither gate said anything");
}

/// Nothing selected is NOT refused here: each verb has its own better message for that.
#[test]
fn nothing_selected_is_not_a_remote_refusal() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    assert!(!app.refuse_if_remote("pausing a session"));
    assert!(!app.dispatch_if_remote(&["--pause"]).is_remote());
}

/// A host the row names but the config no longer has is reported, not silently ignored.
#[test]
fn a_row_whose_host_vanished_from_the_config_says_so() {
    let mut v = remote_view("goneaway", &summary());
    v.host = Some("goneaway".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    assert!(
        app.dispatch_if_remote(&["--pause"]).is_remote(),
        "it was handled here"
    );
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
    assert!(app.dispatch_if_remote(&["--pause"]).is_remote());
    app.drain_sent_writes();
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

/// An EMPTY target adds nothing, and lands back on the LIST rather than the dashboard — the
/// human came from there and usually has another host to deal with.
#[test]
fn adding_an_empty_host_adds_nothing() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.begin_add_host();
    assert!(matches!(app.mode, UiMode::EditingHost { .. }));
    app.submit_host_edit();
    assert!(matches!(app.mode, UiMode::Hosts { .. }), "back to the list");
    assert!(app.remote.is_empty());
    assert!(app.status.contains("nothing added"), "{:?}", app.status);
}

/// A duplicate target is refused rather than polled twice. Checked against the PREFERENCES, which
/// are what survives a restart — the fleet is built from them.
#[test]
fn adding_a_host_twice_is_refused() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.settings.hosts = vec![RemoteHost::new("dup.invalid")];
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("dup.invalid")]);
    app.begin_add_host();
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        for c in "dup.invalid".chars() {
            input.insert(c);
        }
    }
    app.submit_host_edit();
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
    app.remote = RemoteFleet::idle_for_test(vec![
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
        crate::tests::make_executable(&path);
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
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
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
    assert!(app.dispatch_if_remote(&["--pause"]).is_remote());
    app.drain_sent_writes();
    // THE HOST IS NAMED, as it is for every dispatched verb: the answer can land after the
    // selection moved, so "alpha" alone would not say which alpha.
    assert_eq!(app.status, "alpha on devbox: paused");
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
    assert!(app.dispatch_if_remote(&["--pause"]).is_remote());
    app.drain_sent_writes();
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
    assert!(app.dispatch_if_remote(&["--pause"]).is_remote());
    app.drain_sent_writes();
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
    assert!(app.dispatch_if_remote(&["--pause"]).is_remote());
    app.drain_sent_writes();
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
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    // DISPATCHED, not delivered: the far host's words arrive through the drain. These fixtures run
    // the job inline (`spawn_write`), so the answer is already in the slot by the next line.
    let outcome = app
        .deliver_remote(&target, "hello")
        .expect("the stub answered")
        .expect("a remote target");
    assert!(
        matches!(outcome, crate::app::sending::Delivered::Dispatched(_)),
        "{outcome:?}"
    );

    app.drain_sent_messages();

    assert_eq!(app.status, "alpha on devbox: sent");
}

/// A LOCAL target returns `None`, so the caller writes to the pane itself.
#[test]
fn a_local_target_is_not_delegated() {
    let mut v = remote_view("devbox", &summary());
    v.host = None;
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: None,
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    assert_eq!(app.deliver_remote(&target, "hi").unwrap(), None);
}

/// A TARGET IS SAVED BEFORE IT IS POLLED: a host that polls but was not persisted would vanish on
/// restart with no explanation.
#[test]
fn a_new_host_is_saved_and_polled() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.settings_path = dir.path().join("pmtui.json");
    app.begin_add_host();
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        for c in "  fresh.invalid  ".chars() {
            input.insert(c);
        }
    }
    app.submit_host_edit();

    assert!(
        app.status.contains("added fresh.invalid"),
        "{:?}",
        app.status
    );
    assert_eq!(app.remote.hosts().len(), 1, "it is being polled");
    let saved = std::fs::read_to_string(&app.settings_path).unwrap();
    assert!(saved.contains("fresh.invalid"), "persisted: {saved}");
}

/// A SAVE THAT FAILS adds nothing — not even to the in-memory list, which would otherwise poll a
/// host that is gone after a restart.
#[test]
fn a_host_that_cannot_be_saved_is_not_added() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    // A path under a FILE, so `create_dir_all` on its parent cannot succeed.
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("not-a-dir");
    std::fs::write(&blocker, "x").unwrap();
    app.settings_path = blocker.join("pmtui.json");

    app.begin_add_host();
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        for c in "doomed.invalid".chars() {
            input.insert(c);
        }
    }
    app.submit_host_edit();
    assert!(app.status.contains("could not save"), "{:?}", app.status);
    assert!(app.remote.is_empty(), "nothing is polled");
    assert!(app.settings.hosts.is_empty(), "and nothing is remembered");
}

/// `submit_add_host` outside its own mode does nothing: every verb is reachable three ways and
/// none of them may act on a field that is not open.
#[test]
fn submitting_a_host_outside_the_field_does_nothing() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    let before = app.status.clone();
    app.submit_host_edit();
    assert!(app.remote.is_empty());
    assert_eq!(app.status, before, "it said nothing");
}

/// `Enter` with NOTHING SELECTED queues no attach rather than reaching for row zero.
#[test]
fn an_attach_with_nothing_selected_is_a_no_op() {
    let mut app = crate::tests::app_with(vec![], UiMode::Normal);
    app.attach_remote();
    assert!(app.pending_remote_attach.is_none());
}

/// A SEND to a row whose host left the config, and to one that has not answered: both are errors
/// the caller sees, never a silent success.
#[test]
fn a_remote_message_needs_a_configured_host_that_has_answered() {
    let target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };

    // The row names a host the config no longer has.
    let mut v = remote_view("goneaway", &summary());
    v.host = Some("goneaway".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let why = app.deliver_remote(&target, "hi").expect_err("refused");
    assert!(
        format!("{why:#}").contains("no longer configured"),
        "{why:#}"
    );

    // A configured host that has not answered a poll yet has no registry path to pass.
    let mut app = app_on_host("devbox");
    let why = app.deliver_remote(&target, "hi").expect_err("refused");
    assert!(
        format!("{why:#}").contains("has not answered yet"),
        "{why:#}"
    );

    // A TARGET NAMING A HOST IS THAT HOST'S, even when no row currently matches the id — the
    // row may have scrolled out or the poll may be mid-refresh, and the far host is the authority
    // on whether the session exists. It answers "no such session"; what must NOT happen is
    // falling back to typing into a LOCAL pane of the same name, which is what a lookup by id
    // used to do.
    let mut app = app_on_host("devbox");
    let other = crate::send::SendTarget {
        id: "nobody".into(),
        ..target.clone()
    };
    let why = app
        .deliver_remote(&other, "hi")
        .expect_err("still delegated");
    assert!(format!("{why:#}").contains("devbox"), "{why:#}");

    // A target with NO host is the caller's to type, whatever rows exist.
    let mut app = app_on_host("devbox");
    let local = crate::send::SendTarget {
        host: None,
        ..target.clone()
    };
    assert_eq!(app.deliver_remote(&local, "hi").unwrap(), None);
}

/// A REFUSED SEND IS NEVER REPORTED AS DELIVERED, and an old host is told to update.
#[test]
fn a_refused_remote_message_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };

    let busy = stub_ssh(
        d.path(),
        "ssh-send-busy",
        r#"{"command":"session","verb":"message","id":"alpha","state":"busy","changed":false,"detail":"a human is attached"}"#,
        3,
    );
    // A REFUSAL ARRIVES THROUGH THE DRAIN, like a success — the dispatch itself only says it went.
    // Every one of these keeps a word `render::chrome::status_is_failure` matches, because a status
    // it does not match is drawn GREEN, and a refused send that looks delivered is the one outcome
    // this whole path exists to prevent.
    let (mut app, _k) = app_with_answering_host(&busy, "/r/registry.json");
    app.deliver_remote(&target, "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert!(app.status.contains("a human is attached"), "{}", app.status);
    assert!(crate::status_is_failure(&app.status), "{}", app.status);

    let old = stub_ssh(d.path(), "ssh-send-old", "pmtui: unknown argument", 2);
    let (mut app, _k) = app_with_answering_host(&old, "/r/registry.json");
    app.deliver_remote(&target, "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert!(
        app.status.contains("needs a pmtui update"),
        "{}",
        app.status
    );
    assert!(crate::status_is_failure(&app.status), "{}", app.status);

    // SSH ITSELF NEVER STARTED, so nothing was sent — said as a failure.
    let (mut app, _k) = app_with_answering_host("/definitely/not/an/ssh", "/r/registry.json");
    app.deliver_remote(&target, "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert!(app.status.contains("could not reach"), "{}", app.status);
    assert!(crate::status_is_failure(&app.status), "{}", app.status);
}

/// A FAILURE AFTER THE COMMAND STARTED IS NOT A FAILED SEND EITHER, even when no exit code comes
/// back at all.
///
/// `run_delegated_write` answers `Err` for an oversize read, an IO error and a failed `wait` — and
/// every one of those happens with the far `session --message` ALREADY RUNNING. Reported by
/// `pmtui-codex`, which built a stub that performed its side effect and then answered 4 MiB + 1: the
/// side effect was there and the dashboard said the send had failed. The stub below does the same —
/// it writes a marker, so the test can prove the far command ran.
#[test]
fn a_send_whose_answer_was_lost_after_it_ran_is_unknown_rather_than_failed() {
    let d = tempfile::tempdir().unwrap();
    let marker = d.path().join("it-ran");
    let path = d.path().join("ssh-send-oversize");
    // `yes` is bounded by `head` so the script cannot run away if the read bound ever changes.
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\n: > '{}'\nyes 0123456789abcdef | head -c 5000000\n",
            marker.display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&path);

    let (mut app, _k) = app_with_answering_host(&path.display().to_string(), "/r/registry.json");
    let target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    app.deliver_remote(&target, "hi").unwrap().unwrap();
    app.drain_sent_messages();

    assert!(marker.exists(), "the far command ran: {}", app.status);
    assert!(
        app.status.contains("may or may not have arrived"),
        "{}",
        app.status
    );
    assert!(
        !app.status.contains("send failed"),
        "nothing here knows that it failed: {}",
        app.status
    );
    // It still names the row, and still reads as trouble.
    assert!(app.status.contains("alpha"), "{}", app.status);
    assert!(crate::status_is_failure(&app.status), "{}", app.status);
}

/// QUITTING REPORTS EVERYTHING A SEND STILL HAD TO SAY: the ones still out, AND the one that
/// answered too late to be drawn.
///
/// `q` breaks the loop before the frame's drain, so a send that finished since the last one has its
/// result sitting in the slot — a refusal, possibly. The first version of this reported only the
/// PENDING ones, which dropped that with no screen and no log line; `pmtui-codex` measured it and
/// pointed out that this very test asserted the wrong thing.
#[test]
fn quitting_reports_both_the_sends_still_out_and_the_one_that_just_answered() {
    let d = tempfile::tempdir().unwrap();
    let busy = stub_ssh(
        d.path(),
        "ssh-send-refused-late",
        r#"{"command":"session","verb":"message","id":"alpha","state":"busy","changed":false,"detail":"attached there \u2014 type it in that pane"}"#,
        3,
    );
    let (mut app, _k) = app_with_answering_host(&busy, "/r/registry.json");
    assert!(app.report_sends_at_exit().is_none(), "nothing is out yet");

    let held = crate::tests::held_jobs();
    let sink = std::sync::Arc::clone(&held);
    app.spawn_write = Box::new(move |job| {
        if let Ok(mut jobs) = sink.lock() {
            jobs.push(job);
        }
    });
    let one = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    let two = crate::send::SendTarget {
        id: "beta".into(),
        session: "pm-beta-1".into(),
        ..one.clone()
    };
    app.deliver_remote(&one, "hi").unwrap().unwrap();
    app.deliver_remote(&two, "hi too").unwrap().unwrap();

    // BOTH ARE PENDING, and quitting names each destination without claiming anything was cancelled.
    let warning = app.report_sends_at_exit().expect("two sends are out");
    assert!(warning.contains("alpha on devbox"), "{warning}");
    assert!(warning.contains("beta on devbox"), "{warning}");
    assert!(warning.contains("may or may not have arrived"), "{warning}");
    assert!(
        !warning.contains("cancel"),
        "quitting cancels nothing: {warning}"
    );

    // ALPHA'S ANSWER LANDS, and `q` comes before the next drain would have shown it. The refusal
    // must still be reported AND logged — it is the only record a person will have.
    let first = held.lock().unwrap().remove(0);
    first();
    let report = app
        .report_sends_at_exit()
        .expect("one answered, one still out");
    assert!(
        report.contains("type it in that pane"),
        "the far side's refusal: {report}"
    );
    let pending_line = report
        .lines()
        .find(|line| line.contains("still on their way"))
        .expect("one is still pending: {report}");
    assert!(
        pending_line.contains("beta on devbox") && !pending_line.contains("alpha on devbox"),
        "only beta is still out: {pending_line}"
    );
    let logged = crate::tests::log_lines(&app);
    assert!(
        logged
            .iter()
            .any(|line| line.contains("type it in that pane")),
        "and it is in the log, because the status pane is gone: {logged:?}"
    );
}

/// TWO ROWS LOSING THE SAME LINK GET TWO DIFFERENT SENTENCES. The unknown wording named only the
/// host, so alpha and beta produced the SAME string — and `record_status` drops a repeat of the
/// newest line, so the second answer vanished from the log as well as the screen. Reported by
/// `pmtui-codex`.
#[test]
fn two_rows_losing_one_link_are_each_named() {
    let d = tempfile::tempdir().unwrap();
    let dropped = stub_ssh(d.path(), "ssh-send-dropped-two", "", 255);
    let (mut app, _k) = app_with_answering_host(&dropped, "/r/registry.json");
    let one = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    let two = crate::send::SendTarget {
        id: "beta".into(),
        session: "pm-beta-1".into(),
        ..one.clone()
    };
    app.deliver_remote(&one, "to alpha").unwrap().unwrap();
    app.deliver_remote(&two, "to beta").unwrap().unwrap();
    app.drain_sent_messages();

    let logged = crate::tests::log_lines(&app);
    assert!(
        logged.iter().any(|line| line.contains("alpha")),
        "alpha's unknown fate: {logged:?}"
    );
    assert!(
        logged.iter().any(|line| line.contains("beta")),
        "beta's unknown fate: {logged:?}"
    );
}

/// A LINK THAT DIED AFTER DISPATCH IS NOT A FAILED SEND. 255 is ssh's own code, so the far
/// `session --message` may already have typed the turn — the status says the fate is unknown and
/// points at the far pane, rather than inviting a second copy of a human's prose.
#[test]
fn a_dropped_link_leaves_the_send_unknown_rather_than_failed() {
    let d = tempfile::tempdir().unwrap();
    let dropped = stub_ssh(d.path(), "ssh-send-dropped", "", 255);
    let (mut app, _k) = app_with_answering_host(&dropped, "/r/registry.json");
    let target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    app.deliver_remote(&target, "hi").unwrap().unwrap();
    app.drain_sent_messages();
    assert!(
        app.status.contains("may or may not have arrived"),
        "{}",
        app.status
    );
    assert!(app.status.contains("check the far pane"), "{}", app.status);
    // Still drawn as trouble, and NOT as "send failed" — nothing here knows that it failed.
    assert!(crate::status_is_failure(&app.status), "{}", app.status);
    assert!(!app.status.contains("send failed"), "{}", app.status);
}

/// A 0 EXIT WITH NO READABLE DOCUMENT still counts as delivered — the far pmtui took it — and
/// says so in its own words.
#[test]
fn a_silent_but_successful_send_is_still_reported() {
    let d = tempfile::tempdir().unwrap();
    let stub = stub_ssh(d.path(), "ssh-send-quiet", "", 0);
    let (mut app, _k) = app_with_answering_host(&stub, "/r/registry.json");
    let target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    let outcome = app.deliver_remote(&target, "hi").unwrap().unwrap();
    assert!(
        matches!(outcome, crate::app::sending::Delivered::Dispatched(_)),
        "{outcome:?}"
    );

    app.drain_sent_messages();

    assert!(app.status.contains("delivered to alpha"), "{}", app.status);
}

/// `a` ON A FAR JOB refuses naming its host: the commit lives in that host's worktree, and the
/// local fallbacks ("no worktree of its own", "gone from the list") would each be false.
#[test]
fn applying_a_far_jobs_commit_names_its_host() {
    let mut s = summary();
    s.job = true;
    let mut app = crate::tests::app_with(vec![remote_view("devbox", &s)], UiMode::Normal);
    app.begin_apply();
    assert!(app.status.contains("belongs to devbox"), "{}", app.status);
    assert!(
        app.status.contains("applying a job's commit"),
        "{}",
        app.status
    );
}

/// `s` ON A FAR JOB refuses before any composer opens, and the route every surface reads says so:
/// its host would refuse only after the human had typed.
#[test]
fn messaging_a_far_job_is_refused_up_front() {
    let mut s = summary();
    s.job = true;
    let v = remote_view("devbox", &s);
    assert_eq!(
        crate::decide::message_route(&v),
        crate::decide::MessageRoute::Job
    );
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.begin_send();
    assert!(matches!(app.mode, UiMode::Normal), "no composer opened");
    assert!(app.status.contains("is a job"), "{}", app.status);
}

/// `m`, `r` AND `f` ON A FAR JOB refuse before any overlay opens, as the spec requires of a job
/// row: none of them asks its host, which would refuse only after the human had confirmed.
#[test]
fn autopilot_restart_and_fork_refuse_a_far_job_up_front() {
    let mut s = summary();
    s.job = true;
    let mut app = crate::tests::app_with(vec![remote_view("devbox", &s)], UiMode::Normal);
    app.cycle_tier();
    assert!(matches!(app.mode, UiMode::Normal), "m: {:?}", app.mode);
    assert!(app.status.contains("is a job"), "m: {}", app.status);
    app.status.clear();
    app.begin_restart();
    assert!(matches!(app.mode, UiMode::Normal), "r: {:?}", app.mode);
    assert!(app.status.contains("is a job"), "r: {}", app.status);
    app.status.clear();
    app.fork_for_row(&(Some("devbox".into()), "alpha".into()));
    assert!(app.status.contains("is a job"), "f: {}", app.status);
}

/// NO CHIP OFFERS WHAT A JOB ROW REFUSES: `s`, `m`, `r` and `f` are absent on a far job, while
/// `Enter` (watch it) and the same keys on its parent stay.
#[test]
fn a_far_jobs_keybar_offers_only_what_acts() {
    let parent = remote_view("devbox", &summary());
    let mut s = summary();
    s.id = "kid-1".into();
    s.job = true;
    let job = remote_view("devbox", &s);
    let keys = |app: &crate::App| -> Vec<&'static str> {
        crate::normal_chips(app)
            .into_iter()
            .map(|chip| chip.key)
            .collect()
    };
    let mut app = crate::tests::app_with(vec![parent, job], UiMode::Normal);
    let on_parent = keys(&app);
    for key in ["s", "m", "r", "f"] {
        assert!(on_parent.contains(&key), "parent lost {key}: {on_parent:?}");
    }
    app.selected = 1;
    let on_job = keys(&app);
    for key in ["s", "m", "r", "f", "p"] {
        assert!(!on_job.contains(&key), "job offers {key}: {on_job:?}");
    }
    assert!(on_job.contains(&"Enter"), "{on_job:?}");
}

/// A FINISHED FAR JOB (paused, dirty) IS NOT A PAUSED SESSION: Enter refuses it here rather than
/// asking its host to resume a job, and no `Resume` chip is offered.
#[test]
fn a_finished_far_job_offers_and_does_no_resume() {
    let mut s = summary();
    s.job = true;
    s.enabled = false;
    let mut app = crate::tests::app_with(vec![remote_view("devbox", &s)], UiMode::Normal);
    let keys: Vec<&str> = crate::normal_chips(&app)
        .into_iter()
        .map(|chip| chip.key)
        .collect();
    assert!(!keys.contains(&"Enter"), "{keys:?}");
    app.request_attach();
    assert!(app.status.contains("is a job"), "{}", app.status);
    assert!(app.pending_remote_attach.is_none(), "no ssh attach queued");

    // A RUNNING far job keeps Enter: it attaches, so the human can watch it.
    s.enabled = true;
    let app = crate::tests::app_with(vec![remote_view("devbox", &s)], UiMode::Normal);
    let keys: Vec<&str> = crate::normal_chips(&app)
        .into_iter()
        .map(|chip| chip.key)
        .collect();
    assert!(keys.contains(&"Enter"), "{keys:?}");
}

/// `p` ON A JOB refuses, local as far: a local pause killed a running job and left it reading as
/// finished, and the far host refuses one already.
#[test]
fn pausing_a_job_is_refused_local_and_far() {
    let mut s = summary();
    s.job = true;
    let mut local = remote_view("devbox", &s);
    local.host = None;
    for v in [remote_view("devbox", &s), local] {
        let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
        app.pause_session();
        assert!(app.status.contains("is a job"), "{}", app.status);
    }
}
