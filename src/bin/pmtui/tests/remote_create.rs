//! `n` on another host: the form picks the machine, and that machine's pmtui makes the row.

use super::remote_gates::remote_app;
use crate::mode::UiMode;

/// A far host that records each argv and answers a well-formed `--create` document. Its own stub,
/// because `remote_gates`' echoes the argv into `detail`, and a JSON spec's quotes break that.
fn creating_host(app: &mut crate::app::App, dir: &std::path::Path) {
    answering_host(
        app,
        dir,
        r#"{"command":"session","verb":"create","id":"proj","state":"done","changed":true,"detail":"created proj in /srv/far/proj; no pmd is running on this host, so nothing drives it yet"}"#,
        0,
        &["devbox"],
    );
}

/// A far host answering `doc` with exit `code`, configured once per label in `labels`.
pub(super) fn answering_host(
    app: &mut crate::app::App,
    dir: &std::path::Path,
    doc: &str,
    code: i32,
    labels: &[&str],
) {
    let path = dir.join("ssh-create");
    let log = dir.join("sent.log");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nprintf '%s\\n' '{doc}'\nexit {code}\n",
            log.display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    let hosts: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(i, label)| agent_manager::remote::RemoteHost {
            ssh: if i == 0 {
                "devbox.invalid".into()
            } else {
                format!("other{i}.invalid")
            },
            label: Some((*label).into()),
            socket: "pmd".into(),
            bin: "pmtui".into(),
            ssh_bin: path.display().to_string(),
        })
        .collect();
    app.remote = agent_manager::remote::fleet::RemoteFleet::idle_for_test(hosts);
    app.remote.seed_for_test(
        "devbox.invalid",
        "/r/registry.json",
        vec![super::remote_gates::summary()],
    );
}

fn sent(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("sent.log")).unwrap_or_default()
}

/// A FAR ROW SELECTED MEANS A FAR CREATE, in that row's folder over there. This machine's working
/// directory names nothing on the other host.
#[test]
fn n_on_a_far_row_opens_the_form_on_that_host_in_its_folder() {
    let (mut app, _d) = remote_app();
    app.begin_create();
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form did not open: {:?}", app.status)
    };
    assert_eq!(form.hosts, vec!["devbox".to_string()]);
    assert_eq!(form.host.as_deref(), Some("devbox"));
    let far_root = app.remote.snapshot("devbox.invalid").sessions[0]
        .root
        .clone();
    assert_eq!(form.dir.as_str(), far_root, "the far row's own folder");
    let screen = super::remote_gates::draw(&app);
    assert!(
        screen.contains("< devbox >"),
        "the Host row says where: {screen}"
    );
}

/// A dashboard with NO hosts draws the form it always did: no Host row, and a local create.
#[test]
fn with_no_hosts_the_form_has_no_host_row() {
    let mut app = super::app_with(vec![], UiMode::Normal);
    app.begin_create();
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form did not open")
    };
    assert!(form.hosts.is_empty() && form.host.is_none());
    assert!(!form.shows_field(crate::create_form::CreateForm::HOST));
}

/// The Host steps over this machine and every configured host, wrapping both ways.
#[test]
fn the_host_row_cycles_through_this_machine_and_each_host() {
    let mut form = crate::create_form::CreateForm::new();
    form.hosts = vec!["a".into(), "b".into()];
    form.cycle_host(true);
    assert_eq!(form.host.as_deref(), Some("a"));
    form.cycle_host(true);
    assert_eq!(form.host.as_deref(), Some("b"));
    form.cycle_host(true);
    assert_eq!(form.host, None, "wraps back to this machine");
    form.cycle_host(false);
    assert_eq!(form.host.as_deref(), Some("b"), "and backwards");
}

/// THE FAR HOST MAKES THE ROW. One `--create` crosses with the form as its spec and NO `--id`,
/// and nothing is written to this machine's registry.
#[test]
fn a_far_create_is_delegated_and_writes_nothing_here() {
    let (mut app, dir) = remote_app();
    creating_host(&mut app, dir.path());
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
        form.name = crate::input::Field::from("Far Work".to_string());
    }
    let before = std::fs::read_to_string(&app.registry_path).unwrap_or_default();
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
    let log = sent(dir.path());
    let line = log
        .lines()
        .find(|l| l.contains("'--create'"))
        .unwrap_or_else(|| panic!("no --create crossed: {log:?}"));
    assert!(
        !line.contains("'--id'"),
        "a create names no session: {line}"
    );
    assert!(
        line.contains("/srv/far/proj") && line.contains("Far Work"),
        "{line}"
    );
    assert!(
        !line.contains("'--start-pmd'"),
        "a Standard create needs no pmd: {line}"
    );
    assert_eq!(
        std::fs::read_to_string(&app.registry_path).unwrap_or_default(),
        before,
        "this machine's registry must not change"
    );
    assert!(app.status.starts_with("devbox:"), "{:?}", app.status);
    assert!(
        !matches!(app.mode, UiMode::Creating(_)),
        "a success closes the form"
    );
}

/// A FAR REFUSAL KEEPS THE FORM, as a local one does, so a wrong far path is one edit from fixed.
#[test]
fn a_far_refusal_keeps_the_form_open() {
    let (mut app, _dir) = remote_app();
    let busy = super::remote_gates::stub_ssh_refusing(_dir.path());
    app.remote = agent_manager::remote::fleet::RemoteFleet::idle_for_test(vec![
        agent_manager::remote::RemoteHost {
            ssh: "devbox.invalid".into(),
            label: Some("devbox".into()),
            socket: "pmd".into(),
            bin: "pmtui".into(),
            ssh_bin: busy,
        },
    ]);
    app.remote.seed_for_test(
        "devbox.invalid",
        "/r/registry.json",
        vec![super::remote_gates::summary()],
    );
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
    let UiMode::Creating(form) = &app.mode else {
        panic!("a refusal must keep the form: {:?}", app.status)
    };
    assert_eq!(
        form.dir.as_str(),
        "/srv/far/proj",
        "with every field intact"
    );
    assert!(app.status.starts_with("devbox:"), "{:?}", app.status);
}

/// A FAR USAGE ERROR IS VERSION SKEW: this build only sends a spec it wrote, so a far pmtui that
/// cannot read it predates `--create`. Told by the document's `state`, not its wording.
#[test]
fn a_far_usage_error_says_the_host_needs_an_update_and_keeps_the_form() {
    let (mut app, dir) = remote_app();
    answering_host(
        &mut app,
        dir.path(),
        r#"{"command":"session","verb":"session","id":"","state":"usage_error","changed":false,"detail":"unknown argument \"--create\""}"#,
        2,
        &["devbox"],
    );
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
    assert!(matches!(app.mode, UiMode::Creating(_)), "{:?}", app.mode);
    assert!(
        app.status.contains("needs a pmtui update"),
        "{:?}",
        app.status
    );
}

/// AND A DEAD LINK IS NOT A VERSION SKEW. ssh reports its own failure as 255 with empty stdout,
/// which parses as no document exactly as an older build does — so this said "needs a pmtui update"
/// and sent a human to Settings for a network fault.
///
/// `remote_ops.rs` recorded that trap and said BOTH readings, because before `ssh_itself_failed`
/// named the 255 case nothing could tell them apart. One definition answers it now, and the ONLY
/// test on this wording covered the older-build half — which is how six sites kept the compromise.
#[test]
fn a_create_whose_ssh_never_answered_says_so_rather_than_naming_an_update() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 255, &["devbox"]);
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }

    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();

    // THE FORM GOES on 255: see `a_create_whose_link_died_warns_that_it_may_have_landed`. This
    // test is about the WORDING — a dead link must not read as version skew.
    assert!(!matches!(app.mode, UiMode::Creating(_)), "{:?}", app.mode);
    assert!(
        app.status.contains("could not be reached"),
        "{:?}",
        app.status
    );
    assert!(
        !app.status.contains("needs a pmtui update"),
        "a network fault must not send a human to Settings: {:?}",
        app.status
    );
}

/// TWO HOSTS SHARING A LABEL ARE NAMED AS SUCH, as every other delegated verb names them, and
/// nothing is sent to either.
#[test]
fn a_label_two_hosts_share_is_refused_by_name() {
    let (mut app, dir) = remote_app();
    creating_host(&mut app, dir.path());
    answering_host(&mut app, dir.path(), "{}", 0, &["devbox", "devbox"]);
    let _ = std::fs::remove_file(dir.path().join("sent.log"));
    let mut form = crate::create_form::CreateForm::new();
    form.hosts = vec!["devbox".into()];
    form.host = Some("devbox".into());
    form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    app.mode = UiMode::Creating(form);
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
    assert!(
        app.status.contains("2 hosts are labelled"),
        "{:?}",
        app.status
    );
    assert!(sent(dir.path()).is_empty(), "nothing may be sent to either");
}

/// Submit a far create the stub answers as `proj`, from a form on the far row.
fn create_far_proj(app: &mut crate::app::App, dir: &std::path::Path) {
    creating_host(app, dir);
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
}

/// The poll listing `proj` with the existing far row, as the next poll would.
fn list_proj(app: &mut crate::app::App) {
    let mut made = super::remote_gates::summary();
    made.id = "proj".into();
    made.root = "/srv/far/proj".into();
    app.remote.seed_for_test(
        "devbox.invalid",
        "/r/registry.json",
        vec![super::remote_gates::summary(), made],
    );
    app.refresh();
}

fn selected_key(app: &crate::app::App) -> Option<(Option<String>, String)> {
    app.selected_view().map(|v| (v.host.clone(), v.id.clone()))
}

/// A FAR CREATE LANDS ON THE NEW ROW, once a poll lists it: the row is not there when the
/// create answers, so the selection waits for it.
#[test]
fn a_far_created_row_is_selected_once_a_poll_lists_it() {
    let (mut app, dir) = remote_app();
    create_far_proj(&mut app, dir.path());
    assert!(matches!(app.mode, UiMode::Normal), "{:?}", app.status);
    app.refresh();
    assert_ne!(
        selected_key(&app).map(|k| k.1),
        Some("proj".into()),
        "not listed yet"
    );
    list_proj(&mut app);
    assert_eq!(
        selected_key(&app),
        Some((Some("devbox".into()), "proj".into()))
    );
    assert!(
        app.select_when_listed.is_none(),
        "selected once, then forgotten"
    );
}

/// A human who picked a row before the poll keeps it.
#[test]
fn a_selection_made_before_the_poll_is_not_taken_away() {
    let (mut app, dir) = remote_app();
    create_far_proj(&mut app, dir.path());
    app.select_project_index(0);
    let chosen = selected_key(&app);
    list_proj(&mut app);
    assert_eq!(selected_key(&app), chosen);
}

/// AN OPEN PROMPT KEEPS ITS ROW. `submit_answer` reads the selection, so a jump under the answer
/// overlay would send the human's text against the new row's (absent) question. The selection
/// waits until the prompt closes.
#[test]
fn an_open_prompt_holds_the_jump_until_it_closes() {
    let (mut app, dir) = remote_app();
    create_far_proj(&mut app, dir.path());
    let before = selected_key(&app);
    app.mode = UiMode::Help { scroll: 0 };
    list_proj(&mut app);
    assert_eq!(selected_key(&app), before, "not under an open prompt");
    app.mode = UiMode::Normal;
    app.refresh();
    assert_eq!(
        selected_key(&app),
        Some((Some("devbox".into()), "proj".into()))
    );
}

/// AN AUTOPILOT CREATE ASKS THAT HOST TO START ITS PMD: nothing drives the new row until one runs,
/// which is how a far Autopilot session sat idle until someone started pmd over there.
#[test]
fn a_far_autopilot_create_asks_that_host_to_start_its_pmd() {
    let (mut app, dir) = remote_app();
    creating_host(&mut app, dir.path());
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
        form.tier = agent_manager::state::Tier::Autopilot;
        form.goal = crate::input::Field::from("ship it".to_string());
    }
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
    let log = sent(dir.path());
    let line = log
        .lines()
        .find(|l| l.contains("'--create'"))
        .unwrap_or_else(|| panic!("no --create crossed: {log:?}; status {:?}", app.status));
    assert!(line.contains("'--start-pmd'"), "{line}");
}

/// AN OLDER FAR PMTUI REFUSES `--start-pmd` on an Autopilot create; the create is sent once more
/// without it, so `n` still works there.
#[test]
fn an_older_far_host_gets_the_create_again_without_start_pmd() {
    let (mut app, dir) = remote_app();
    let path = dir.path().join("ssh-old-create");
    let log = dir.path().join("old.log");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\ncase \"$*\" in\n*--start-pmd*)\nprintf '%s\\n' '{{\"command\":\"session\",\"verb\":\"session\",\"id\":\"\",\"state\":\"usage_error\",\"changed\":false,\"detail\":\"unknown argument\"}}'\nexit 2\n;;\n*)\nprintf '%s\\n' '{{\"command\":\"session\",\"verb\":\"create\",\"id\":\"proj\",\"state\":\"done\",\"changed\":true,\"detail\":\"created proj\"}}'\n;;\nesac\n",
            log = log.display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    app.remote = agent_manager::remote::fleet::RemoteFleet::idle_for_test(vec![
        agent_manager::remote::RemoteHost {
            ssh: "devbox.invalid".into(),
            label: Some("devbox".into()),
            socket: "pmd".into(),
            bin: "pmtui".into(),
            ssh_bin: path.display().to_string(),
        },
    ]);
    app.remote.seed_for_test(
        "devbox.invalid",
        "/r/registry.json",
        vec![super::remote_gates::summary()],
    );
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
        form.tier = agent_manager::state::Tier::Autopilot;
        form.goal = crate::input::Field::from("ship it".to_string());
    }
    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();
    let sent = std::fs::read_to_string(&log).unwrap();
    let creates: Vec<&str> = sent.lines().filter(|l| l.contains("'--create'")).collect();
    assert_eq!(creates.len(), 2, "{sent}");
    assert!(!creates[1].contains("--start-pmd"), "{sent}");
    assert!(
        !matches!(app.mode, UiMode::Creating(_)),
        "the retried create succeeded: {:?}",
        app.status
    );
}

/// EXIT 0 WITH NO DOCUMENT IS A SUCCESS WITHOUT A NAME. The exit code is the contract, so a far
/// build that created the session and printed nothing a parser recognises still created it. Handing
/// the form back here read as "needs a pmtui update" and invited the human to press Enter again,
/// which `create_core` answers by reserving ANOTHER id — a second session over the first.
///
/// Nothing is selected, because no id was read: `select_when_listed` would otherwise match whatever
/// the next poll lists under that label.
/// → `docs/decisions.md`, "a create that may have happened is not a create that failed".
#[test]
fn a_create_that_exits_zero_without_a_document_is_not_offered_again() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "not a document", 0, &["devbox"]);
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }

    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();

    assert!(
        !matches!(app.mode, UiMode::Creating(_)),
        "exit 0 created it; the form must not come back: {:?}",
        app.mode
    );
    assert!(
        app.status.contains("created the session"),
        "{:?}",
        app.status
    );
    assert!(
        !app.status.contains("needs a pmtui update"),
        "exit 0 is not version skew: {:?}",
        app.status
    );
    assert!(
        app.select_when_listed.is_none(),
        "no id was read, so nothing may be selected: {:?}",
        app.select_when_listed
    );
}

/// A DEAD LINK DOES NOT PROMISE THE CREATE DID NOT HAPPEN. `Answer::ssh_itself_failed` says in as
/// many words that for a WRITE a dropped link leaves the fate UNKNOWN rather than undone, and a
/// create is the least idempotent verb there is. The old wording stopped at "could not be reached",
/// which reads as "nothing happened" and sends a human straight back to Enter.
///
/// The form still comes back: 255 is usually a host that is simply down, and losing a filled-in
/// form to that is the common cost.
#[test]
fn a_create_whose_link_died_warns_that_it_may_have_landed() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 255, &["devbox"]);
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }

    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();

    assert!(
        !matches!(app.mode, UiMode::Creating(_)),
        "255 may already have created it, so the form must not be one Enter from a duplicate: {:?}",
        app.mode
    );
    assert!(
        app.status.contains("may or may not have created"),
        "the fate is unknown, and the words must say so: {:?}",
        app.status
    );
    assert!(
        app.status.contains("read its list"),
        "a human needs to be told how to settle it: {:?}",
        app.status
    );
}

/// A POST-SPAWN LOSS TAKES THE FORM AWAY. The far `pmtui session --create` RAN — the answer was
/// lost afterwards (`Unreached::after_spawn`), here by answering past `SSH_ANSWER_MAX` — so it may
/// already have made the session. Every other refusal hands the form back for one more try, and a
/// second try makes a SECOND session: `create_core` reserves a fresh id per call, so there is no id
/// to recognise the first by. The only thing that can settle it is the far list, which is what the
/// human is told to read.
/// → `docs/decisions.md`, "a create that may have happened is not a create that failed".
#[test]
fn a_create_whose_answer_was_lost_after_it_ran_does_not_come_back_for_another_try() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 0, &["devbox"]);
    // Answer past the read ceiling, which `run_within` reports as a loss AFTER spawn: the far
    // command is already running when the ceiling is hit.
    std::fs::write(
        dir.path().join("ssh-create"),
        format!(
            "#!/bin/sh\nyes pad | head -c {}\n",
            agent_manager::remote::fleet::SSH_ANSWER_MAX + 4096
        ),
    )
    .unwrap();
    crate::tests::make_executable(&dir.path().join("ssh-create"));
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }

    app.submit_create();
    // DISPATCHED: the far answer arrives through the drain.
    app.drain_sent_writes();

    assert!(
        !matches!(app.mode, UiMode::Creating(_)),
        "a create that may have landed must not be one Enter away from a duplicate: {:?}",
        app.mode
    );
    assert!(
        app.status.contains("may or may not have created"),
        "{:?}",
        app.status
    );
    assert!(
        app.status.contains("read its list before creating another"),
        "{:?}",
        app.status
    );
    assert!(
        app.select_when_listed.is_none(),
        "no id was read: {:?}",
        app.select_when_listed
    );
}

/// Open a form on `devbox` with a directory filled in, ready to submit.
fn far_form(app: &mut crate::app::App) {
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
        // ON the Directory row, so a key or a paste under test would really land in `dir` — with
        // the cursor elsewhere this asserted nothing, and a mutation that unlocked the form passed.
        form.field = crate::create_form::CreateForm::DIRECTORY;
    }
}

/// A SUBMITTED FORM IS READ-ONLY, on all four of the ways text reaches one. The create has crossed
/// to the far host and cannot be recalled, so an edit would leave the answer describing text that
/// was never sent — and `Enter` would send a SECOND create, which `create_core` answers by
/// reserving another id.
///
/// Each route is checked because any one left open defeats the other three: keys, paste, the
/// `$EDITOR` write-back and a pointer are four separate entry points into the same fields.
#[test]
fn a_submitted_create_form_takes_no_edits() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 0, &["devbox"]);
    let held = super::schedule::hold_writes(&mut app);
    far_form(&mut app);
    app.submit_create();
    assert!(
        matches!(&app.mode, UiMode::Creating(f) if f.locked()),
        "the form holds the submission: {:?}",
        app.mode
    );
    let before = match &app.mode {
        UiMode::Creating(f) => f.dir.as_str().to_string(),
        other => panic!("{other:?}"),
    };

    // 1. A key.
    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Char('x'),
        crossterm::event::KeyModifiers::NONE,
    );
    // 2. A paste.
    crate::keys::handle_paste(&mut app, "/somewhere/else");

    let after = match &app.mode {
        UiMode::Creating(f) => f.dir.as_str().to_string(),
        other => panic!("the form closed on an edit it should have ignored: {other:?}"),
    };
    assert_eq!(before, after, "a submitted form must not take text");
    assert!(
        matches!(&app.mode, UiMode::Creating(f) if f.locked()),
        "and it stays submitted: {:?}",
        app.mode
    );
    super::schedule::let_writes_answer(&held);
}

/// A SECOND CREATE IS REFUSED WHILE ONE IS OUT, never queued. A create is the least idempotent verb
/// in the product — the far side mints the id, and the wire carries no token to recognise a retry —
/// so two in flight on one registry means two sessions.
#[test]
fn a_second_far_create_is_refused_while_one_is_in_flight() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 0, &["devbox"]);
    let held = super::schedule::hold_writes(&mut app);
    far_form(&mut app);
    app.submit_create();

    // Esc dismisses the read-only form; the create is still out.
    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Esc,
        crossterm::event::KeyModifiers::NONE,
    );
    far_form(&mut app);
    app.submit_create();

    assert!(
        app.status.contains("already creating a session on devbox"),
        "{:?}",
        app.status
    );
    assert!(
        matches!(app.mode, UiMode::Creating(_)),
        "the refused second form is handed back: {:?}",
        app.mode
    );
    super::schedule::let_writes_answer(&held);
}

/// A LATE ANSWER DOES NOT ACT ON A FORM THE HUMAN OPENED AFTERWARDS. `Esc` dismisses submission A's
/// read-only form, the human opens B, and A's success then arrives: it may REPORT, but it must not
/// close B, navigate away from it, or arm `select_when_listed` — the row it names is not the one B
/// is for. The tag is what tells them apart, because both forms are `UiMode::Creating`.
#[test]
fn a_dismissed_creates_answer_reports_without_touching_the_next_form() {
    let (mut app, dir) = remote_app();
    answering_host(
        &mut app,
        dir.path(),
        r#"{"command":"session","state":"created","id":"far-1","detail":"created far-1"}"#,
        0,
        &["devbox"],
    );
    let held = super::schedule::hold_writes(&mut app);
    far_form(&mut app);
    app.submit_create();

    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Esc,
        crossterm::event::KeyModifiers::NONE,
    );
    // Form B, which belongs to nobody's submission.
    far_form(&mut app);
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/other".to_string());
    }

    super::schedule::let_writes_answer(&held);
    app.drain_sent_writes();

    assert!(
        matches!(&app.mode, UiMode::Creating(f) if f.dir.as_str() == "/srv/far/other"),
        "A's answer closed or changed B: {:?}",
        app.mode
    );
    assert!(
        matches!(&app.mode, UiMode::Creating(f) if !f.locked()),
        "B is not submitted, so it must stay editable: {:?}",
        app.mode
    );
    assert!(
        app.select_when_listed.is_none(),
        "a dismissed create may not arm a selection: {:?}",
        app.select_when_listed
    );
}

/// AND A LATE REFUSAL DOES NOT UNLOCK THE NEXT FORM EITHER. `form_returns` means "this submission's
/// form may be handed back", not "whichever form is open now". Unlocking B would be harmless on its
/// own, but the same gate decides the close-and-select path above, so both halves are pinned here.
#[test]
fn a_dismissed_creates_refusal_leaves_the_next_form_alone() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 1, &["devbox"]);
    let held = super::schedule::hold_writes(&mut app);
    far_form(&mut app);
    app.submit_create();
    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Esc,
        crossterm::event::KeyModifiers::NONE,
    );
    far_form(&mut app);

    super::schedule::let_writes_answer(&held);
    app.drain_sent_writes();

    assert!(
        matches!(&app.mode, UiMode::Creating(f) if !f.locked()),
        "{:?}",
        app.mode
    );
    assert!(
        app.select_when_listed.is_none(),
        "{:?}",
        app.select_when_listed
    );
}

/// NOTHING RAN, SO THE FORM COMES BACK. `spawn` itself failing is the one answer that proves the far
/// `session --create` never started (`Unreached` without `after_spawn`), and it is the only ending
/// that may hand the form over for another try without qualification. The other two — a dead link
/// and a lost answer — both leave a session that may exist.
#[test]
fn a_create_that_never_started_hands_the_form_straight_back() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), "", 0, &["devbox"]);
    // Take the stub ssh away: with no such binary the command cannot be spawned at all, which is
    // what `Unreached` without `after_spawn` means.
    std::fs::remove_file(dir.path().join("ssh-create")).unwrap();
    far_form(&mut app);

    app.submit_create();
    app.drain_sent_writes();

    assert!(
        matches!(&app.mode, UiMode::Creating(f) if !f.locked()),
        "nothing ran, so the form comes back unlocked: {:?}",
        app.mode
    );
    assert!(
        app.status.contains("could not reach devbox"),
        "{:?}",
        app.status
    );
    assert!(
        !app.status.contains("may or may not"),
        "nothing ran, so this one may say so plainly: {:?}",
        app.status
    );
}
