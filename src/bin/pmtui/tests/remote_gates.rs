//! EVERY VERB, on a row that lives on another machine. One test per gate site, because the gate
//! is on the ACTION and every action is reachable by key, pointer and keybar chip — a site that
//! loses its gate would let `Enter` start a LOCAL session wearing another machine's id.
//!
//! The ssh is a stub script, so these run with no host and no network.

use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::remote::fleet::parse_listing;
use agent_manager::remote::view::remote_view;
use agent_manager::remote::{RemoteFleet, RemoteHost};
use agent_manager::view::SessionSummary;

use crate::mode::{PickTarget, UiMode};

/// The listing the stub host answers with — one agent-loop session, `alpha`, under `/w/alpha`.
const LISTING: &str = r#"{"registry":"/r/registry.json","sessions":[
  {"id":"alpha","name":"alpha","root":"/w/alpha","engine":"claude","job":false,
   "enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,
   "next_action":"","working_confirmed":false,"attached":false,"live":false,"self":false}]}"#;

fn summary() -> SessionSummary {
    parse_listing(LISTING).unwrap().remove(0)
}

/// A stub `ssh` that answers a LISTING with the listing and anything else with one `done`
/// document.
///
/// Both arms still matter, but NO LONGER because of a poll: no caller of this spawns one any more
/// (`RemoteFleet::idle_for_test`). The `--list` arm is read by
/// `the_fleet_read_keeps_rows_when_the_answer_is_not_a_listing`, which calls `fleet::fetch`
/// directly. That a stub answering the session document to EVERYTHING fed the poll a garbage pane
/// set is the bug those fixtures had; see `docs/decisions.md`.
fn stub_ssh(dir: &std::path::Path) -> String {
    let path = dir.join("ssh-done");
    // The detail ECHOES THE ARGV, so a delegation test can assert WHICH verb crossed rather than
    // only that something did — the same stub answered every verb identically, so passing
    // `--pause` where `--restart` was meant would have passed.
    let done = r#"{"command":"session","verb":"v","id":"alpha","state":"done","changed":true,"detail":"alpha: done over there"#;
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$*\" in\n*--list*)\ncat <<'LISTEOF'\n{LISTING}\nLISTEOF\n;;\n*)\nprintf '%s [%s]\"}}\\n' '{done}' \"$*\"\n;;\nesac\n"
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.display().to_string()
}

/// A dashboard whose one selected row is `alpha` on `devbox`, and whose `devbox` answers.
fn remote_app() -> (crate::app::App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    // NO POLL THREAD. It was `spawn`, and "seeded as well as polled" was not a belt-and-braces
    // measure but a RACE: the thread assigns `HostSnapshot::panes`, which `pane_gone` reads BEFORE
    // the seeded preview, so `a_remote_row_says_loading_until_its_capture_answers` held only while
    // the thread had not answered yet — and a loaded CI runner let it answer first.
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    (app, dir)
}

/// The status line the stub produces, so each delegation asserts it REACHED the host.
const DELEGATED: &str = "alpha: done over there";

/// The status a delegation leaves when the far host ran `verb`. The stub echoes its own argv into
/// the detail, so this asserts WHICH verb crossed the wire.
fn delegated_with(verb: &str) -> impl Fn(&str) -> bool + '_ {
    move |status: &str| status.starts_with(DELEGATED) && status.contains(verb)
}

/// `s`, through the real key handler: a pointer and a keybar chip reach the same place.
fn press_s(app: &mut crate::app::App) {
    crate::keys::handle_key(
        app,
        crossterm::event::KeyCode::Char('s'),
        crossterm::event::KeyModifiers::NONE,
    );
}

// ---- the delegated verbs: the far host writes its own files -----------------------------

/// `p` — the pause switch is in the far registry, so the far pmtui flips it.
#[test]
fn pausing_is_delegated() {
    let (mut app, _d) = remote_app();
    app.pause_session();
    assert!(app.status.starts_with(DELEGATED));
}

/// `d` — removing a remote session is delegated WITH `--yes`: there is nobody to ask over ssh,
/// and the dashboard already confirmed it here.
#[test]
fn removing_is_delegated() {
    let (mut app, _d) = remote_app();
    app.remove_project("alpha", "pm-alpha-1");
    assert!(app.status.starts_with(DELEGATED));
}

/// `m` — the dial lives in the far host's own `config.json`. BOTH directions are reachable: the
/// verb is derived from what the row says now, not from a default.
#[test]
fn the_autonomy_dial_is_delegated_in_both_directions() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.cycle_tier();
    assert!(app.status.starts_with(DELEGATED));

    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.cycle_tier();
    assert!(app.status.starts_with(DELEGATED));
}

/// `R` — the label lives in the far registry. The prompt is LOCAL, so the human renames a remote
/// row with the same keys and the same field.
#[test]
fn renaming_is_delegated_after_a_local_prompt() {
    let (mut app, _d) = remote_app();
    app.begin_rename();
    if let UiMode::Renaming { input, .. } = &mut app.mode {
        for c in "Build".chars() {
            input.insert(c);
        }
    } else {
        panic!("the field opened: {:?}", app.mode);
    }
    app.submit_rename();
    assert!(app.status.starts_with(DELEGATED));
    assert!(matches!(app.mode, UiMode::Normal), "the field closed");
}

/// The cadence is PARSED HERE and WRITTEN THERE, so a mistyped unit behaves identically on both
/// kinds of row and the far side clamps it with the same code.
#[test]
fn the_cadence_is_parsed_locally_and_written_remotely() {
    let (mut app, _d) = remote_app();
    // `c` applies only where something drives the row, remote or not.
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.begin_cadence_edit();
    if let UiMode::EditingCadence { input, .. } = &mut app.mode {
        for _ in 0..8 {
            input.backspace();
        }
        for c in "20m".chars() {
            input.insert(c);
        }
    } else {
        panic!("the field opened: {:?}", app.mode);
    }
    app.submit_cadence_edit();
    assert!(app.status.starts_with(DELEGATED));
    assert!(matches!(app.mode, UiMode::Normal));
}

// ---- the verbs that still refuse -------------------------------------------------------

/// `Enter` goes over ssh and NEVER touches local tmux — the local launch path would read "no
/// session by that name" as permission to start one.
#[test]
fn enter_attaches_over_ssh() {
    let (mut app, _d) = remote_app();
    app.request_attach();
    let queued = app.pending_remote_attach.expect("an ssh attach was queued");
    assert!(queued.argv.join(" ").contains("attach-session"));
    assert!(app.pending_chat.is_none(), "nothing local was launched");
    assert!(app.pending_create_chat.is_none());
}

/// `r` IS DELEGATED NOW. The confirmation is local — a restart throws away the turn in flight,
/// which is the human's call either way — and the far host runs the same `session_ops::restart`.
/// `begin_restart` must build that prompt WITHOUT the local registry: a remote row is not in it,
/// and the shared lookup answered "gone from the list".
#[test]
fn restarting_confirms_locally_and_is_performed_by_the_host() {
    let (mut app, _d) = remote_app();
    app.begin_restart();
    assert!(
        !app.status.contains("gone from the list"),
        "a remote row is not in this registry, and that is not an error: {}",
        app.status
    );
    match &app.mode {
        UiMode::Confirming { id, what, .. } => {
            assert_eq!(id, "alpha");
            assert!(matches!(what, crate::mode::Confirmable::Restart));
        }
        other => panic!("r did not reach its confirmation: {other:?}"),
    }

    // CONFIRMED: the host performs it, and nothing local is launched under the remote row's id.
    app.restart_agent("alpha");
    assert!(delegated_with("--restart")(&app.status), "{}", app.status);
    assert!(app.pending_chat.is_none(), "nothing local was launched");
    assert!(app.pending_create_chat.is_none());
}

/// `f` IS DELEGATED NOW, and only its host can do it: a fork reads the SOURCE'S LIVE PANE under
/// that machine's input lock, so the far `pmtui session --fork` runs the same `fork_core` there.
#[test]
fn forking_an_idle_remote_row_is_performed_by_its_host() {
    let (mut app, _d) = remote_app();
    // The listing's own idle report, which is what the view-level refusal reads.
    app.projects[0].agent_working = Some(false);
    app.request_fork(false);
    assert!(delegated_with("--fork")(&app.status), "{}", app.status);
    assert!(app.pending_fork.is_none(), "nothing local was queued");
    assert!(app.pending_chat.is_none());
}

/// AND THE VIEW-LEVEL REFUSAL STILL COMES FIRST, for either machine: it is computed from the
/// listing, so a source that is mid-turn or attached is refused HERE rather than after a round
/// trip that the far host would refuse anyway.
#[test]
fn forking_a_busy_remote_row_is_refused_without_a_round_trip() {
    let (mut app, _d) = remote_app();
    app.projects[0].agent_working = Some(true);
    app.request_fork(false);
    assert!(
        app.status.contains("still working"),
        "the local refusal must name the reason: {}",
        app.status
    );
    assert!(
        !app.status.starts_with(DELEGATED),
        "no round trip was made: {}",
        app.status
    );
    assert!(app.pending_fork.is_none());
}

/// THE FOUR PROMPTS THAT READ THIS MACHINE'S REGISTRY refuse a remote row, and the refusal NAMES
/// the host. Each looked the session up by id ALONE, while `refresh` keys the selection on
/// `(host, id)` because two hosts can hold one id — so these are the four sites where a collision
/// wrote to the WRONG MACHINE's session. `AGENTS.md` asked for this gate for `e`/`w` by name.
/// See `docs/decisions.md`.
#[test]
fn the_local_prompts_refuse_a_remote_row_and_name_the_host() {
    for (key, press) in [("g", 0usize), ("i", 1), ("e", 2), ("w", 3)] {
        let (mut app, _d) = remote_app();
        // AUTOPILOT, because `g` and `i` refuse an UNDRIVEN row first and would never reach the
        // registry lookup this gate protects — the refusal has to be the HOST's, not the dial's.
        app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
        app.projects[0].mode = agent_manager::registry::Mode::AgentLoop;
        match press {
            0 => app.begin_goal_edit(),
            1 => app.begin_directive_edit(),
            2 => app.begin_model_pick(PickTarget::Decider),
            _ => app.begin_model_pick(PickTarget::Worker),
        }
        // A NOUN PHRASE then "belongs to <host>". Asserting only that the host is named let
        // `g` and `i` ship "g edits a session's goal belongs to devbox" — `refusal` puts its
        // argument straight in front, and these two were handed the fragment the OTHER messages
        // use. Seen on the real fleet, not here.
        let expect = match press {
            0 => "the goal belongs to devbox",
            1 => "the directive belongs to devbox",
            2 => "the decider engine + model belongs to devbox",
            _ => "the worker model belongs to devbox",
        };
        assert!(
            app.status.contains(expect),
            "{key} must read `{expect}`: {:?}",
            app.status
        );
        assert!(
            !app.status.contains("gone from the list"),
            "{key} must not blame a missing row: {:?}",
            app.status
        );
        assert!(
            matches!(app.mode, UiMode::Normal),
            "{key} opened an overlay on a remote row: {:?}",
            app.mode
        );
    }
}

/// A LOCAL session with the same id as the remote row — the collision these gates exist for, and
/// one that is live on a real fleet (`personal-wiki` on both machines). `app_with` points
/// `registry_path` at `/nonexistent`, so this repoints it at a writable file first.
fn seed_local_namesake(
    app: &mut crate::app::App,
    dir: &tempfile::TempDir,
    id: &str,
) -> std::path::PathBuf {
    let root = dir.path().join(format!("local-{id}"));
    std::fs::create_dir_all(&root).unwrap();
    app.registry_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(ProjectEntry {
        id: id.into(),
        display_name: None,
        root: root.clone(),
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
    });
    reg.save(&app.registry_path).unwrap();
    root
}

/// A CHIP FOR A KEY THAT CAN ONLY REFUSE IS A LIE, and chips are clickable into the same handler.
/// `g`, `i`, `e` and `v` refuse a remote row, and `w` does too at EVERY tier — while `c` and `r`
/// share their old `Applies` variants and ARE delegated, which is why this needed two new
/// local-only variants rather than a conjunct on the shared ones. See `docs/decisions.md`.
#[test]
fn the_keybar_hides_the_local_only_chips_on_a_remote_row() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;

    let bar = crate::tests::line_text(&crate::tests::keybar_line(&app, 200));
    for gone in ["Goal", "Directive", "Decider", "Worker", "Audit"] {
        assert!(!bar.contains(gone), "{gone} is offered but refuses: {bar}");
    }
    // The delegated neighbours on the SAME old variants stay — this must not be a blanket gate.
    for kept in ["Cadence", "Restart"] {
        assert!(
            bar.contains(kept),
            "{kept} is delegated and must stay: {bar}"
        );
    }

    // And a LOCAL row still gets all of them.
    let mut local = crate::tests::view("local", agent_manager::view::Posture::Monitoring, vec![]);
    local.tier = Some(agent_manager::state::Tier::Autopilot);
    local.mode = Mode::AgentLoop;
    local.session_live = true;
    local.agent_working = Some(false);
    let local_app = crate::tests::app_with(vec![local], UiMode::Normal);
    // WIDER, because `w` carries the highest shed rank (9) and does not fit a 200-column bar even
    // on a local row — absence there proves nothing, which is why this half needs the room.
    let bar = crate::tests::line_text(&crate::tests::keybar_line(&local_app, 400));
    for kept in ["Goal", "Directive", "Decider", "Worker", "Audit"] {
        assert!(bar.contains(kept), "{kept} missing on a LOCAL row: {bar}");
    }
}

/// THE PREVIEW RESOLVES A ROW AGAINST THIS MACHINE TOO, and it needs NO KEY PRESS — `j`/`k` or a
/// click is enough, so no gate in an action can catch it. With a local namesake the frame read that
/// session's marker, ledger and checkpoint, drew ITS pane under a head chipped `@devbox`, and
/// `fit_agent_pane` resized ITS tmux window. The remote arm must answer instead.
/// See `docs/decisions.md`.
#[test]
fn the_preview_of_a_remote_row_ignores_a_local_namesake() {
    let (mut app, dir) = remote_app();
    app.projects[0].mode = Mode::AgentLoop;
    let root = seed_local_namesake(&mut app, &dir, "alpha");

    // THE LOCAL SESSION'S OWN MARKER, with a status no remote row could produce. `render_preview`
    // reads `needs-you.json` out of `loop_entry`'s paths, so this text on screen IS the local
    // session answering for the remote row. Asserting the remote arm's wording instead proved
    // nothing: `preview_log_source` reaches the same "no agent running there" for a dead local
    // pane, so that version of this test passed with the gate reverted.
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.needs_you().parent().unwrap()).unwrap();
    std::fs::write(
        paths.needs_you(),
        r#"{"seq":1,"state":"working","status":"LOCAL-NAMESAKE-MARKER","next_step":"n"}"#,
    )
    .unwrap();

    let screen = draw(&app);
    assert!(
        !screen.contains("LOCAL-NAMESAKE-MARKER"),
        "the local namesake answered for the remote row: {screen}"
    );
}

/// THE COLLISION THAT MADE IT A WRITE AND NOT A MESSAGE: a LOCAL session sharing the remote row's
/// id. Before the gate, `g` found that local entry by id and opened ITS brief, so a save wrote the
/// wrong machine's `brief.md`. The gate must refuse on `host`, never on "was it found".
#[test]
fn a_local_session_sharing_the_remote_rows_id_is_not_edited_instead() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = agent_manager::registry::Mode::AgentLoop;
    seed_local_namesake(&mut app, &dir, "alpha");

    app.begin_goal_edit();
    assert!(
        app.status.contains("devbox"),
        "the remote row's host, not the local namesake: {:?}",
        app.status
    );
    assert!(
        matches!(app.mode, UiMode::Normal),
        "no goal overlay opened on the local namesake: {:?}",
        app.mode
    );
}

/// `v` reads a LOCAL ledger, which is empty for a remote row — an authoritative-looking empty
/// list is worse than a refusal.
#[test]
fn the_decision_log_refuses() {
    let (mut app, _d) = remote_app();
    app.open_decisions();
    assert!(app.status.contains("the decision log"), "{:?}", app.status);
    assert!(matches!(app.mode, UiMode::Normal), "no view opened");
}

/// `s` SPLITS BY WHAT IS WAITING, the same way it does locally: with nothing open it is the
/// message composer, and with a decision open it is Answer. Both halves are delegated, so neither
/// refuses any more — what refuses is a decision only the pane can take.
#[test]
fn s_opens_the_composer_or_the_answer_by_what_is_waiting() {
    let (mut app, _d) = remote_app();
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Sending { .. }),
        "nothing open, so the composer: {:?}",
        app.mode
    );

    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].stops = vec![agent_manager::state::Stop {
        id: "s1".into(),
        kind: "question".into(),
        risk_class: agent_manager::state::RiskClass::Low,
        question: "which?".into(),
        options: vec![],
        context_ref: None,
        status: "awaiting_reply".into(),
        needs_attach: false,
    }];
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Answering { .. }),
        "a decision open, so Answer: {:?}",
        app.mode
    );
}

// ---- the preview, which is the only thing a remote row reads from the far side ----------

/// THE AGENT'S OWN PANE, over ssh. The tmux name is COMPUTED from the id and the root the listing
/// carries, so nothing new is needed on the far host — and the first frame says "loading" because
/// the fetch is a thread that outlasts it.
#[test]
fn a_remote_rows_preview_shows_the_far_pane() {
    let (app, _d) = remote_app();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(screen.contains("loading from the host"), "{screen}");

    app.remote
        .seed_preview_for_test("devbox.invalid", &session, "> the far agent is working");
    app.preview_capture.borrow_mut().take();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(screen.contains("the far agent is working"), "{screen}");
    assert!(
        screen.contains("· live"),
        "the title names the source: {screen}"
    );
}

/// A BLANK capture is not a transcript: it falls back to the loading message rather than drawing
/// an empty pane that reads as an agent with nothing to say.
#[test]
fn a_blank_remote_capture_is_not_shown_as_a_transcript() {
    let (app, _d) = remote_app();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.remote
        .seed_preview_for_test("devbox.invalid", &session, "   \n \n");

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    assert!(
        crate::tests::screen_text(&terminal).contains("loading from the host"),
        "a blank capture keeps the loading message"
    );
}

// ---- the list itself: remote rows join it, and the selection survives a tick -----------

/// EVERY HOST'S ROWS JOIN ONE LIST, so the grouping, `j`/`k`, the selection band and the hit
/// regions all work on them unchanged. A frame reads only the last poll answer — never ssh.
#[test]
fn a_refresh_merges_every_hosts_rows_into_the_one_list() {
    let (mut app, d) = remote_app();
    // A LOCAL row too, so the merge is proven rather than the replacement.
    let reg = d.path().join("registry.json");
    let root = d.path().join("local");
    std::fs::create_dir_all(&root).unwrap();
    let mut r = agent_manager::registry::Registry::default();
    r.projects.push(agent_manager::registry::ProjectEntry {
        id: "here".into(),
        display_name: None,
        root,
        enabled: true,
        mode: agent_manager::registry::Mode::AgentLoop,
        engine: Some(agent_manager::registry::Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    });
    r.save(&reg).unwrap();
    app.registry_path = reg;

    app.refresh();
    let ids: Vec<(Option<String>, String)> = app
        .projects
        .iter()
        .map(|v| (v.host.clone(), v.id.clone()))
        .collect();
    assert!(ids.contains(&(None, "here".to_string())), "{ids:?}");
    assert!(
        ids.contains(&(Some("devbox".to_string()), "alpha".to_string())),
        "{ids:?}"
    );
}

/// THE SELECTION IS KEYED BY HOST AND ID TOGETHER. Two machines can hold the same session id, so
/// an id alone would move the band to the other machine's row on the next tick.
#[test]
fn the_selection_survives_a_tick_by_host_and_id() {
    let (mut app, d) = remote_app();
    let reg = d.path().join("registry.json");
    let root = d.path().join("local");
    std::fs::create_dir_all(&root).unwrap();
    let mut r = agent_manager::registry::Registry::default();
    // The SAME id as the remote row, which is the case an id-only key gets wrong.
    r.projects.push(agent_manager::registry::ProjectEntry {
        id: "alpha".into(),
        display_name: None,
        root,
        enabled: true,
        mode: agent_manager::registry::Mode::AgentLoop,
        engine: Some(agent_manager::registry::Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    });
    r.save(&reg).unwrap();
    app.registry_path = reg;
    app.refresh();

    let remote_at = app
        .projects
        .iter()
        .position(|v| v.host.is_some())
        .expect("the remote row is in the list");
    app.selected = remote_at;
    app.refresh();
    let still = app.selected_view().expect("something is selected");
    assert_eq!(
        (still.host.as_deref(), still.id.as_str()),
        (Some("devbox"), "alpha"),
        "the band stayed on the remote row, not the local one with the same id"
    );
}

/// THE POLL'S OWN READ, from this binary: a listing is parsed and anything else is an error that
/// LEAVES THE ROWS ALONE. The dashboard links its own copy of the fleet, so the parse that decides
/// whether a host's rows survive is exercised here as well as in the library's tests.
#[test]
fn the_fleet_read_keeps_rows_when_the_answer_is_not_a_listing() {
    let d = tempfile::tempdir().unwrap();
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(d.path()),
    };
    // The stub answers a LISTING for `--list`, which is what the poll asks for.
    let sessions = agent_manager::remote::fleet::fetch(&host).expect("answered");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "alpha");

    // A session-op document is NOT a listing, so it is an error rather than an empty fleet.
    assert!(
        agent_manager::remote::fleet::parse_listing(
            r#"{"command":"session","id":"alpha","state":"done","detail":"x"}"#
        )
        .is_none()
    );
}

/// `s` BEFORE THE FIRST POLL has no far project root, so it cannot compute the pane name — and
/// says so rather than opening a composer whose delivery would have nowhere to go.
#[test]
fn a_composer_needs_the_host_to_have_answered() {
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);
    app.begin_send();
    assert!(matches!(app.mode, UiMode::Normal), "{:?}", app.mode);
    assert!(
        app.status.contains("has not answered yet"),
        "{:?}",
        app.status
    );
}

/// THE WHOLE `s` ROUND TRIP on a remote row: the composer opens, the text is typed, and the submit
/// is delivered by the owning host — the dashboard itself never touches a pane.
#[test]
fn a_message_typed_here_is_delivered_over_there() {
    let (mut app, _d) = remote_app();
    press_s(&mut app);
    let UiMode::Sending { target, .. } = &app.mode else {
        panic!("the composer opened: {:?}", app.mode)
    };
    assert_eq!(target.id, "alpha");
    assert!(
        target.session.starts_with("pm-alpha-"),
        "the computed far pane: {}",
        target.session
    );

    for c in "ship it".chars() {
        crate::keys::handle_key(
            &mut app,
            crossterm::event::KeyCode::Char(c),
            crossterm::event::KeyModifiers::NONE,
        );
    }
    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Enter,
        crossterm::event::KeyModifiers::NONE,
    );
    assert!(
        app.status.starts_with(DELEGATED),
        "the host reported the delivery"
    );
}

// ---- answering a decision that is waiting on another machine ---------------------------

/// A listing carrying an open decision.
fn needy_listing() -> &'static str {
    r#"{"registry":"/r/registry.json","sessions":[
      {"id":"alpha","name":"alpha","root":"/w/alpha","engine":"claude","job":false,
       "enabled":true,"mode":"agent_loop","tier":"autopilot","state":"needs you","needs_you":true,
       "next_action":"answer it","working_confirmed":false,"attached":false,"live":false,
       "self":false,
       "stops":[{"id":"stop-1","kind":"publish","risk_class":"hard",
                 "question":"ship 0.3.1 now?","options":["yes, ship it","no, wait"],
                 "status":"awaiting_reply","needs_attach":false}]}]}"#
}

/// THE QUESTION AND ITS OPTIONS CROSS THE WIRE, so the preview can show what is being asked
/// rather than only that somebody is wanted. `needs_you` says a human is needed; `stops` says
/// what for — and without them a remote row read "NEEDS YOU" with nothing to act on.
#[test]
fn a_remote_rows_decision_is_shown_with_its_options() {
    let s = parse_listing(needy_listing()).unwrap().remove(0);
    assert_eq!(s.stops.len(), 1);
    let v = remote_view("devbox", &s);
    assert_eq!(v.stops[0].question, "ship 0.3.1 now?");
    assert_eq!(v.stops[0].options, ["yes, ship it", "no, wait"]);

    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(screen.contains("ship 0.3.1 now?"), "{screen}");
    assert!(screen.contains("yes, ship it"), "the options too: {screen}");
}

/// An App on a stub host whose selected row has one open decision.
fn needy_app() -> (crate::app::App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let s = parse_listing(needy_listing()).unwrap().remove(0);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);
    (app, dir)
}

/// `s` ON A NEEDY REMOTE ROW OPENS ANSWER, and the chosen option is settled by the owning host.
/// The overlay's resolution runs HERE, over the options the listing carried, so only the chosen
/// text crosses — the far ledger is what decides whether the question is still open.
#[test]
fn a_remote_decision_is_answered_by_its_host() {
    let (mut app, _d) = needy_app();
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Answering { .. }),
        "the answer overlay opened: {:?}",
        app.mode
    );
    app.submit_answer();
    assert!(
        app.status.starts_with(DELEGATED),
        "the host wrote the answer"
    );
    assert!(matches!(app.mode, UiMode::Normal));
}

/// TYPED TEXT BEATS THE HIGHLIGHTED OPTION, the same precedence the local path keeps: "none of
/// these — do X instead" has to stay expressible on a remote row too.
#[test]
fn a_typed_remote_answer_is_sent_instead_of_the_option() {
    let (mut app, _d) = needy_app();
    press_s(&mut app);
    if let UiMode::Answering { input, .. } = &mut app.mode {
        for c in "neither, ask me tomorrow".chars() {
            input.insert(c);
        }
    }
    app.submit_answer();
    assert!(app.status.starts_with(DELEGATED));
}

/// A DECISION ONLY THE PANE CAN TAKE still refuses, and names the attach — the far dashboard
/// refuses the same ones, which is why `needs_attach` is on the wire at all.
#[test]
fn a_remote_pane_dialog_still_needs_an_attach() {
    let doc = needy_listing().replace("\"needs_attach\":false", "\"needs_attach\":true");
    let s = parse_listing(&doc).unwrap().remove(0);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);

    press_s(&mut app);
    assert!(matches!(app.mode, UiMode::Normal), "{:?}", app.mode);
    assert!(app.status.contains("attach"), "{:?}", app.status);
}

/// A TYPED ANSWER THAT RESOLVES TO NOTHING reopens on the SAME decision rather than dropping to
/// the dashboard: the human meant to answer, and making them press `s` again to be told the same
/// thing is a dead end wearing a status line.
#[test]
fn an_unanswerable_remote_submit_reopens_the_same_decision() {
    let doc = needy_listing().replace(r#"["yes, ship it","no, wait"]"#, "[]");
    let s = parse_listing(&doc).unwrap().remove(0);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);

    press_s(&mut app);
    assert!(matches!(app.mode, UiMode::Answering { .. }));
    // No options to highlight and nothing typed: there is no answer to send.
    app.submit_answer();
    assert!(
        matches!(app.mode, UiMode::Answering { .. }),
        "still on the decision: {:?}",
        app.mode
    );
    assert!(app.status.contains("type an answer"), "{:?}", app.status);
}

/// A DECISION THAT WENT WHILE THE OVERLAY WAS UP wrote nothing, and says so.
#[test]
fn a_remote_decision_answered_elsewhere_is_reported() {
    let (mut app, _d) = needy_app();
    press_s(&mut app);
    // The far host settled it, so the next poll's row has no stops.
    app.projects[0].stops.clear();
    app.submit_answer();
    assert!(app.status.contains("already answered"), "{:?}", app.status);
}

/// A PAUSED REMOTE ROW RESUMES, which is what `Enter` means on a paused row locally — and `p`
/// routes here for exactly that. Landing in an ssh attach instead left such a row with NOTHING
/// that could resume it: `p` pauses what is already paused, and no verb delegated `--resume`.
#[test]
fn a_paused_remote_row_is_resumed_rather_than_attached() {
    let doc = LISTING.replace("\"enabled\":true", "\"enabled\":false");
    let s = parse_listing(&doc).unwrap().remove(0);
    assert!(!s.enabled, "the listing says paused");

    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    app.request_attach();
    assert!(app.status.starts_with(DELEGATED), "the host resumed it");
    assert!(
        app.pending_remote_attach.is_none(),
        "and no ssh attach was queued"
    );
}

/// `p` ON A PAUSED REMOTE ROW goes through the same route, because `p` is bound to the attach
/// action on a paused row — through the real key handler, since that binding is the whole reason
/// the defect was reachable.
#[test]
fn p_on_a_paused_remote_row_resumes_it_too() {
    let doc = LISTING.replace("\"enabled\":true", "\"enabled\":false");
    let s = parse_listing(&doc).unwrap().remove(0);
    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Char('p'),
        crossterm::event::KeyModifiers::NONE,
    );
    assert!(app.status.starts_with(DELEGATED));
    assert!(app.pending_remote_attach.is_none());
}

/// A RUNNING remote row still attaches: the resume arm must not swallow the ordinary case.
#[test]
fn a_running_remote_row_still_attaches() {
    let (mut app, _d) = remote_app();
    assert!(app.projects[0].enabled, "the fixture is running");
    app.request_attach();
    assert!(app.pending_remote_attach.is_some(), "{:?}", app.status);
}

/// TWO MACHINES CAN HOLD THE SAME SESSION ID — the same project checked out on a laptop and a
/// devbox — so a send must be routed by the TARGET'S OWN host, never by a lookup on the id.
///
/// With an id-only lookup, `plan_send` saw "this id is remote" and returned `Send` immediately
/// for the LOCAL row too: no pane probe, no attached-human gate, no unsent-draft gate, no chat
/// lock. Then the delivery picked whichever row the list held first. Either the text went to the
/// other machine, or it was typed into the local pane with no gate at all — the one thing
/// `send_decision` exists to prevent.
#[test]
fn a_local_row_sharing_an_id_with_a_remote_one_keeps_every_local_gate() {
    let s = summary();
    let mut remote = remote_view("devbox", &s);
    remote.host = Some("devbox".into());
    // The LOCAL row of the same name, listed FIRST so an id-only lookup would still find the
    // remote one and mis-route.
    let mut local = remote_view("devbox", &s);
    local.host = None;

    let dir = tempfile::tempdir().unwrap();
    let mut app = crate::tests::app_with(vec![local, remote], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    // A LOCAL target of that id is NOT delegated, whatever the other row says.
    let local_target = crate::send::SendTarget {
        id: "alpha".into(),
        host: None,
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    assert_eq!(
        app.deliver_remote(&local_target, "hi").unwrap(),
        None,
        "a local target is the caller's to type"
    );

    // And its plan still goes through the real gate, which refuses: no pane is alive here.
    match app.plan_send(&local_target, "hi") {
        crate::send::SendPlan::Refuse(why) => {
            assert!(
                !why.contains("sent to"),
                "a refusal, not a delegation: {why}"
            )
        }
        crate::send::SendPlan::Send(receipt) => {
            panic!("the local gate was skipped: {receipt}")
        }
    }

    // The REMOTE target of the same id still delegates.
    let remote_target = crate::send::SendTarget {
        host: Some("devbox".into()),
        ..local_target.clone()
    };
    assert!(
        app.deliver_remote(&remote_target, "hi").unwrap().is_some(),
        "the remote one is its host's to deliver"
    );
}

/// A DECISION OPEN ON THE OTHER MACHINE'S ROW must not refuse a send to this pane. The stop check
/// matched on the id alone, so two rows of one name shared each other's refusals.
#[test]
fn a_stop_on_another_machines_row_does_not_refuse_this_one() {
    let s = summary();
    let mut remote = remote_view("devbox", &s);
    remote.host = Some("devbox".into());
    remote.tier = Some(agent_manager::state::Tier::Autopilot);
    remote.stops = vec![agent_manager::state::Stop {
        id: "stop-1".into(),
        kind: "ambiguity".into(),
        risk_class: agent_manager::state::RiskClass::Low,
        question: "which?".into(),
        options: vec![],
        context_ref: None,
        status: "awaiting_reply".into(),
        needs_attach: false,
    }];
    let mut local = remote_view("devbox", &s);
    local.host = None;

    let mut app = crate::tests::app_with(vec![local, remote], UiMode::Normal);
    let local_target = crate::send::SendTarget {
        id: "alpha".into(),
        host: None,
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    if let crate::send::SendPlan::Refuse(why) = app.plan_send(&local_target, "hi") {
        assert!(
            !why.contains("stop open"),
            "refused for the OTHER machine's decision: {why}"
        );
    }
}

/// A PANE THAT IS NOT THERE IS NOT LOADING. The background fetch keeps its last text on a failed
/// capture — a pane that could not be read has not gone blank — so a row whose terminal is GONE
/// had nothing to keep and sat on "loading from the host…" for as long as it stayed selected.
/// Nine of the ten rows on the author's own devbox are in exactly that state.
///
/// THE SIGNAL IS THE CAPTURE'S EXIT CODE, not the listing's `live` flag. An earlier version of
/// this fix read `live`, which is computed from `$TMUX` on the far side and so arrives `false`
/// for EVERY row — it told a running session it was not running, and passed its test only because
/// the fixture hand-wrote a value real ssh output cannot emit.
#[test]
fn a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].enabled = false;
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);

    let screen = draw(&app);
    assert!(
        !screen.contains("loading from the host"),
        "a dead pane must not promise a load that never comes: {screen}"
    );
    assert!(
        screen.contains("no agent running there") && screen.contains("Enter to resume"),
        "a paused row's way back is Enter: {screen}"
    );
}

/// AN ENABLED ROW WHOSE PANE IS GONE HAS NO KEY HERE. `Enter` on an enabled remote row attaches,
/// and attaching to a session that is not there is not a way out — `r` is one of the three verbs
/// that still refuse on a remote row. So that row must not be told to press Enter.
#[test]
fn an_enabled_remote_row_with_no_pane_is_not_told_to_press_enter() {
    let (app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    assert!(app.projects[0].enabled, "the fixture row is enabled");
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);

    let screen = draw(&app);
    assert!(screen.contains("no agent running there"), "{screen}");
    assert!(
        !screen.contains("Enter to resume"),
        "Enter attaches on an enabled row, so it cannot be offered as the fix: {screen}"
    );
}

/// UNTIL THE FAR TMUX HAS ANSWERED, it says loading — that one does resolve, a moment later. This
/// is the case the `live`-based version got wrong for every running session.
#[test]
fn a_remote_row_says_loading_until_its_capture_answers() {
    let (app, _d) = remote_app();
    let screen = draw(&app);
    assert!(
        screen.contains("loading from the host"),
        "nothing is known about this pane yet: {screen}"
    );
    assert!(!screen.contains("no agent running there"), "{screen}");
}

/// One frame of the dashboard, as text.
fn draw(app: &crate::app::App) -> String {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, app)).unwrap();
    crate::tests::screen_text(&terminal)
}

/// `d` ON A REMOTE ROW MUST REACH ITS CONFIRM. The prompt is local and the removal is delegated,
/// but `begin_delete` looks the row up in THIS machine's registry to name the pane — and a remote
/// row is not in it. That is the shape of bug the remote invariants call out by name: the shared
/// path answers "gone from the list" and the delegating action below never runs.
#[test]
fn d_on_a_remote_row_opens_the_confirm_rather_than_saying_it_is_gone() {
    let (mut app, _d) = remote_app();
    app.begin_delete();
    assert!(
        !app.status.contains("gone from the list"),
        "a remote row is not in the local registry, and that is not an error: {}",
        app.status
    );
    match &app.mode {
        UiMode::Confirming { id, what, .. } => {
            assert_eq!(id, "alpha");
            assert!(matches!(what, crate::mode::Confirmable::Remove));
        }
        other => panic!("d did not reach its confirmation: {other:?}"),
    }
}

/// THE GATE IS ON THE ACTION. `request_fork` queues the work for the NEXT frame, and a refresh
/// between those two frames can move the selection — so `fork_selected` checks the host itself.
/// Without that, a local row carrying the same id (the same project checked out on a laptop and a
/// devbox) would be forked under the remote row's gesture.
#[test]
fn the_fork_action_checks_the_host_itself_not_only_the_key() {
    let (mut app, _d) = remote_app();
    app.projects[0].agent_working = Some(false);
    app.fork_selected();
    assert!(
        delegated_with("--fork")(&app.status),
        "the action delegated: {}",
        app.status
    );
}

/// A WORKING REMOTE ROW IS NOT "TERMINAL OFFLINE". The listing's `live` is computed from `$TMUX` on
/// the far side, so it is false for every row that crossed ssh — and `row_offline` read it, which
/// put a session that was monitoring and mid-turn under PAUSED / OFFLINE with the offline cue on
/// it. The user found this on a real fleet: "prototypes reports wrong status while prototypes is
/// still running fine".
#[test]
fn a_remote_row_the_host_says_is_working_is_not_called_offline() {
    let (mut app, _d) = remote_app();
    // THE HOST LISTS ITS PANE, which is the only thing that can vouch for one. Everything else
    // here is what the devbox actually reports for a healthy autopilot session — including
    // `live: false`, which is what the wire sends for every remote row.
    app.remote.seed_panes_for_test(
        "devbox.invalid",
        &[&agent_manager::tmux::session_name(
            "alpha",
            std::path::Path::new("/w/alpha"),
        )],
    );
    app.refresh();
    assert!(
        !summary().live,
        "the wire's own flag is false for every remote row"
    );
    let v = &mut app.projects[0];
    v.enabled = true;
    v.tier = Some(agent_manager::state::Tier::Autopilot);
    v.posture = agent_manager::view::Posture::Monitoring;
    v.agent_working = Some(true);

    assert!(
        !crate::render::terminal_known_gone(&app.projects[0]),
        "the host listed this pane, so the listing's own false `live` must not override it"
    );
    assert!(
        !crate::render::row_offline(&app.projects[0]),
        "a working remote row must not read offline"
    );
    assert_eq!(
        crate::render::row_group(&app.projects[0]),
        Some("devbox"),
        "a row's section is its machine, and a false `live` must not move it"
    );

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(
        !screen.contains("offline ["),
        "the row still calls it offline: {screen}"
    );

    // AND THE TASK CARD, which is the other place the cue is drawn — only in Board mode, so a
    // Normal-mode frame could never have shown it and asserting there proved nothing.
    app.mode = UiMode::Board;
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let board = crate::tests::screen_text(&terminal);
    assert!(
        !board.contains("terminal offline"),
        "the card still leads with OFFLINE: {board}"
    );
}

/// THE VALUE THE WIRE ACTUALLY SENDS IS `None`. A remote Standard row's turn-end signal is absent
/// (`read_agent_loop` forces `working: None` off a Monitoring run), so every gate must read that as
/// NOT KNOWN rather than as working:
///
/// - `f` must be DELEGATED, not refused. A gate that refused "still working" on a row nobody can
///   prove is working printed a message no human action clears — measured on a real fleet, where a
///   PAUSED remote row said exactly that.
/// - the glyph must not claim RUNNING, because it means working, not merely alive.
#[test]
fn a_remote_row_with_no_turn_signal_is_neither_busy_nor_running() {
    let (mut app, _d) = remote_app();
    // The real-fleet case: a PAUSED remote row, which is what said "still working" out loud.
    let v = &mut app.projects[0];
    v.enabled = false;
    v.tier = Some(agent_manager::state::Tier::Standard);
    v.agent_working = None;
    assert!(
        crate::app::fork_refusal(&app.projects[0]).is_none(),
        "an unknown source is the host's to judge: {:?}",
        crate::app::fork_refusal(&app.projects[0])
    );

    // And the GLYPH, on a row the registry calls running: unknown must not read the same as
    // working, or every remote Standard row wears the running glyph forever.
    let mut unknown = app.projects[0].clone();
    unknown.enabled = true;
    let mut working = unknown.clone();
    working.agent_working = Some(true);
    assert_ne!(
        crate::display::status_glyph(&unknown).0,
        crate::display::status_glyph(&working).0,
        "unknown must not look like working"
    );
}

/// AND A LOCAL ROW IS STILL JUDGED, because for one the flag is real: pmtui asked its own tmux.
#[test]
fn a_local_row_with_no_terminal_still_reads_offline() {
    let mut v = crate::tests::agent_loop_view("local");
    v.host = None;
    v.enabled = true;
    v.session_live = false;
    assert!(crate::render::terminal_known_gone(&v));
    assert!(crate::render::row_offline(&v));
}

/// EVERY OVERLAY THAT ACTS ON A SESSION NAMES THE MACHINE. `Delete alpha?` reads identically
/// whether `y` ends a session here or on a devbox, and these overlays write to the OWNING host's
/// `registry.json`, `config.json` or pane — so the id alone is not enough to decide by.
///
/// A REALISTIC ID AND A REAL TARGET, both deliberately. Every overlay truncates the id against its
/// own hand-counted budget, so the first version of this test — a five-column id and a six-column
/// label — passed while the chip was in fact mangled for an ordinary id and dropped entirely for a
/// long one. The fixtures here are the shapes that found that.
#[test]
fn an_overlay_acting_on_a_remote_row_names_its_host() {
    use crate::mode::Confirmable;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    // A session id is the project FOLDER NAME, sanitized and uncapped, so a long one is ordinary.
    for id in ["alpha", "my-long-session-name-here"] {
        let cases: Vec<(&str, UiMode)> = vec![
            (
                "remove",
                UiMode::Confirming {
                    id: id.into(),
                    session: "pm-alpha-0000".into(),
                    what: Confirmable::Remove,
                },
            ),
            (
                "restart",
                UiMode::Confirming {
                    id: id.into(),
                    session: "pm-alpha-0000".into(),
                    what: Confirmable::Restart,
                },
            ),
            (
                "rename",
                UiMode::Renaming {
                    id: id.into(),
                    current: None,
                    input: crate::input::Field::default(),
                },
            ),
            (
                "cadence",
                UiMode::EditingCadence {
                    id: id.into(),
                    root: std::path::PathBuf::from("/w/alpha"),
                    current: 1800,
                    input: crate::input::Field::default(),
                    then_autopilot: false,
                },
            ),
        ];
        // The same frame with NO overlay, for the comparison below.
        let baseline = {
            let (mut app, _dir) = remote_app();
            app.projects[0].id = id.to_string();
            app.mode = UiMode::Normal;
            let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
            terminal.draw(|f| crate::render::render(f, &app)).unwrap();
            crate::tests::screen_text(&terminal)
                .matches("@devbox")
                .count()
        };
        for (what, mode) in cases {
            let (mut app, _dir) = remote_app();
            app.projects[0].id = id.to_string();
            app.mode = mode;
            let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
            terminal.draw(|f| crate::render::render(f, &app)).unwrap();
            let screen = crate::tests::screen_text(&terminal);
            // COUNTED AGAINST A BASELINE, not merely found: the frame behind the overlay already
            // carries `@devbox` twice — its section header and the preview head — so a bare
            // `contains` passes without the overlay naming anything. Measured: the first version
            // of this test did exactly that. Calibrating against the same frame with no overlay
            // keeps the claim true as the chrome changes. Counting rather than matching
            // `{id} @devbox` because a long id is TRUNCATED and the chip appended after it, which
            // is the fix: the host is never the part that gets cut.
            assert_eq!(
                screen.matches("@devbox").count(),
                baseline + 1,
                "the {what} overlay did not name the machine it acts on, for id {id:?}: {screen}"
            );
        }
    }
}

/// THE RENAME OVERLAY'S `current:` LINE IS THE NAME, NOT THE TITLE. It reports the display name,
/// and the note beside it says an empty save restores the id — so a decorated id made it misreport
/// both. Found by review: the host was being threaded in as the `id` argument itself.
#[test]
fn the_rename_overlay_does_not_put_the_host_in_the_current_name() {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    let (mut app, _dir) = remote_app();
    app.mode = UiMode::Renaming {
        id: "alpha".into(),
        current: None,
        input: crate::input::Field::default(),
    };
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(
        screen.contains("current: alpha") && !screen.contains("current: alpha @"),
        "the current NAME carries the machine: {screen}"
    );
}

/// A REMOTE ROW READS OFFLINE ONLY WHEN ITS HOST SAID THE PANE IS GONE — and says nothing when its
/// host could not be asked, or when the answer names none of its sessions.
///
/// This replaces the old absolute "`terminal_known_gone` is never true for a remote row". That rule
/// existed because the only signal was the listing's `live`, computed from `$TMUX` on the far side
/// and so `false` for every row over ssh; the poll now asks that host's own tmux and `App::refresh`
/// puts the answer on the view.
///
/// TWO SESSIONS, because the interesting case needs the set to match ONE row and miss the other: a
/// set that matches nothing at all is discarded (a mistyped `socket` with a live server of its own
/// would otherwise call a whole fleet offline), so a one-row fixture can never reach "gone".
#[test]
fn a_remote_rows_terminal_is_gone_only_when_its_host_says_so() {
    let (mut app, _dir) = remote_app();
    let mut other = summary();
    other.id = "beta".into();
    other.name = Some("beta".into());
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary(), other]);
    let name = |id: &str| agent_manager::tmux::session_name(id, std::path::Path::new("/w/alpha"));
    let gone = |app: &crate::app::App, id: &str| {
        let v = app
            .projects
            .iter()
            .find(|v| v.id == id)
            .unwrap_or_else(|| panic!("{id} is not in the list"));
        (
            crate::render::terminal_known_gone(v),
            crate::render::row_offline(v),
        )
    };

    // NOT ASKED: neither row may claim anything. `refresh` resolves that with `unwrap_or(true)`.
    app.refresh();
    assert_eq!(gone(&app, "alpha"), (false, false), "not asked is not gone");
    assert_eq!(gone(&app, "beta"), (false, false), "not asked is not gone");

    // THE HOST LISTED BOTH: both present.
    app.remote
        .seed_panes_for_test("devbox.invalid", &[&name("alpha"), &name("beta")]);
    app.refresh();
    assert_eq!(gone(&app, "alpha"), (false, false), "it is there");

    // THE HOST LISTED ONE AND NOT THE OTHER: the missing one is gone, and reads offline.
    app.remote
        .seed_panes_for_test("devbox.invalid", &[&name("beta")]);
    app.refresh();
    assert_eq!(
        gone(&app, "alpha"),
        (true, true),
        "the host listed its sessions and this one was not among them"
    );
    assert_eq!(gone(&app, "beta"), (false, false), "its sibling is fine");

    // A SET THAT MATCHES NOTHING IS NOT AN ANSWER — the mistyped-socket case. Ten sessions do not
    // die at once, so the set is discarded rather than used to call the fleet offline.
    app.remote
        .seed_panes_for_test("devbox.invalid", &["pm-another-fleet-0000"]);
    app.refresh();
    assert_eq!(
        gone(&app, "alpha"),
        (false, false),
        "a set naming none of this host's sessions must be discarded"
    );
}
