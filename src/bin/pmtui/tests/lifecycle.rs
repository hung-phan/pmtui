//! Closing and pausing a row: `d`'s confirm-or-remove, the resume marker a removal
//! clears, the session state a close keeps behind, and what `p`, `m` and Enter do to a
//! paused row.

use super::*;

#[test]
fn confirming_removes_on_y_but_cancels_on_enter_or_other_keys() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "sess");
    let confirming = |reg_path: &Path, root: &Path| {
        let mut app = app_with(
            vec![agent_loop_view("sess")],
            UiMode::Confirming {
                instance: None,
                host: None,
                id: "sess".into(),
                session: session_name("sess", root),
                what: Confirmable::Remove,
            },
        );
        app.registry_path = reg_path.to_path_buf();
        app
    };

    // Enter must CANCEL — the overlay promises "any other key cancels", and
    // Enter=attach in Normal mode, so treating it as confirm is a footgun.
    let mut app = confirming(&reg_path, &root);
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Normal));
    assert!(app.status.contains("cancelled"), "{}", app.status);
    assert_eq!(
        Registry::load(&reg_path).unwrap().projects.len(),
        1,
        "Enter must not remove"
    );

    // Any other non-y key (e.g. 'n') also cancels.
    let mut app = confirming(&reg_path, &root);
    handle_key(&mut app, KeyCode::Char('n'), KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Normal));
    assert_eq!(Registry::load(&reg_path).unwrap().projects.len(), 1);

    // Only an explicit 'y' confirms the removal.
    let mut app = confirming(&reg_path, &root);
    handle_key(&mut app, KeyCode::Char('y'), KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Normal));
    assert!(
        Registry::load(&reg_path).unwrap().projects.is_empty(),
        "y confirmed the removal"
    );
}

#[test]
fn begin_delete_reports_when_entry_is_gone_on_disk() {
    // The in-memory view can outlive the on-disk entry (another pmtui/pmd or a
    // hand-edit removed it). `d` should report, not silently no-op.
    let mut app = app_with(vec![agent_loop_view("ghost")], UiMode::Normal);
    app.registry_path = PathBuf::from("/nonexistent/registry.json");
    app.begin_delete();
    assert!(matches!(app.mode, UiMode::Normal));
    assert!(app.status.contains("gone from the list"), "{}", app.status);
}

// --- S5b: closing an agent-loop session (the only "done") -------------------

#[test]
fn pause_stops_the_driving_and_turns_autopilot_off() {
    // *"Pause can stop the current session or autopilot, then kill claude/codex so it is not
    // running."* and then, correcting the first cut: *"when i press pause, i want to stop
    // autopilot too, only when i press m again, then it start again."*
    //
    // BOTH switches, doing different jobs. `enabled:false` is the pause (pmd's sweep returns
    // there before anything else, and `Enter` lifts it); `autonomy: standard` is autopilot off,
    // so nothing restarts the driving until `m`. The pane kill is best-effort on the test socket
    // (a no-op here) and is asserted against real tmux instead.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_tier(dir.path(), "bot", Tier::Autopilot);
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path.clone();

    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);

    assert!(!enabled_on_disk(&reg_path, "bot"), "{}", app.status);
    // THE DIAL IS OFF, on disk, in the file both pmd and `m` read. This REVERSES the first
    // version of this test, which asserted the tier survived so that `Enter` could restore
    // autopilot: the user's model is that a pause is a stop you can walk away from, and a stop
    // that restarts itself when you press the key that brings the session back is not one.
    assert_eq!(tier_on_disk(&root, "bot"), Tier::Standard);
    // The status must name the undo, because the row's "paused" label does not say what key
    // lifts it — and it must say autopilot is off, which is the part that surprises otherwise.
    assert!(
        app.status.contains("paused")
            && app.status.contains("autopilot off")
            && app.status.contains("Enter"),
        "the status must name what stopped and how to come back: {}",
        app.status
    );
}

#[test]
fn a_ctrl_chord_in_normal_mode_does_not_fire_a_bare_letter_binding() {
    // In raw mode crossterm delivers Ctrl+P as Char('p')+CONTROL. Ctrl+P must NOT pause (which
    // kills the agent, no confirm), and a reflex Ctrl+C should quit — not open the cadence editor
    // (the plain `c` binding). Plain letters still fire.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_tier(dir.path(), "bot", Tier::Autopilot);
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path.clone();

    // Ctrl+P is swallowed: the row stays enabled (not paused) and the mode stays Normal.
    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::CONTROL);
    assert!(
        enabled_on_disk(&reg_path, "bot"),
        "Ctrl+P must not pause the row"
    );
    assert!(matches!(app.mode, UiMode::Normal));
    assert!(!app.should_quit);

    // Plain 'p' still pauses — the binding works without a modifier.
    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    assert!(!enabled_on_disk(&reg_path, "bot"), "plain p still pauses");

    // Ctrl+C quits rather than opening the cadence editor.
    let mut app2 = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app2.registry_path = reg_path.clone();
    handle_key(&mut app2, KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(app2.should_quit, "Ctrl+C quits");
    assert!(
        matches!(app2.mode, UiMode::Normal),
        "Ctrl+C must not open the cadence editor"
    );
}

#[test]
fn m_on_a_paused_row_starts_it_again() {
    // *"only when i press m again, then it start again."* `m` has to be sufficient BY ITSELF,
    // which means it must lift the pause as well as turning the dial: pmd's sweep returns on a
    // disabled row before it ever reads the tier, so writing Autopilot alone would report
    // "→ Autopilot" over a session pmd still skips — the same shape of lie as the pre-m15 chip
    // that said "Autopilot off" and stopped nothing.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_tier(dir.path(), "bot", Tier::Autopilot);
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path.clone();
    // Hold the daemon singleton for this app's socket so the `ensure_daemon` the Autopilot arm
    // runs takes its "already running" branch instead of spawning a real pmd.
    let _held = hold_current_daemon(&reg_path, "pm-test");

    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    assert!(!enabled_on_disk(&reg_path, "bot"), "precondition: paused");
    assert_eq!(tier_on_disk(&root, "bot"), Tier::Standard, "precondition");

    // The view still carries the PRE-pause tier until a refresh; `cycle_tier` reads the dial
    // from disk, so this press flips Standard → Autopilot however the row is painted. It asks
    // for the goal on the way (the seeded brief means an empty save keeps it).
    handle_key(&mut app, KeyCode::Char('m'), KeyModifiers::NONE);
    assert!(
        matches!(
            app.mode,
            UiMode::EditingGoal {
                then_autopilot: true,
                ..
            }
        ),
        "{:?}",
        app.mode
    );
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);

    assert_eq!(
        tier_on_disk(&root, "bot"),
        Tier::Autopilot,
        "{}",
        app.status
    );
    assert!(
        enabled_on_disk(&reg_path, "bot"),
        "`m` must lift the pause too, or pmd skips the row it just promised to drive: {}",
        app.status
    );
    // And it must SAY it did both, so the human does not go looking for a separate resume.
    assert!(
        app.status.contains("unpaused"),
        "one key did two things and the status must name both: {}",
        app.status
    );
    assert!(
        app.spawned_pmd.borrow().is_empty(),
        "this test must not spawn a daemon"
    );
}

#[test]
fn enter_on_a_paused_row_resumes_it_without_restarting_autopilot() {
    // *"When i press enter on pause session, it will resume for me."* — and, per the later
    // ruling, resume means the SESSION is back, not that the driving is back. Enter is otherwise
    // "attach"; on a paused row the way in is to bring it back first.
    for tier in [Tier::Standard, Tier::Autopilot] {
        let dir = tempfile::tempdir().unwrap();
        let (reg_path, root) = reg_with_tier(dir.path(), "bot", tier);
        let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
        app.registry_path = reg_path.clone();

        handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
        assert!(!enabled_on_disk(&reg_path, "bot"), "precondition: paused");

        handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);

        assert!(
            enabled_on_disk(&reg_path, "bot"),
            "{tier:?}: Enter must lift the pause: {}",
            app.status
        );
        assert!(app.status.contains("resumed"), "{tier:?}: {}", app.status);
        // THE DIAL STAYS OFF, from BOTH starting tiers — a row paused from Autopilot comes back
        // as Standard, and pause left an already-Standard row alone. This is the assertion that
        // encodes *"only when i press m again, then it start again"*.
        assert_eq!(
            tier_on_disk(&root, "bot"),
            Tier::Standard,
            "{tier:?}: resume must not restart autopilot"
        );
        // …so the status has to name the key that does, or a resumed session sitting still is
        // indistinguishable from a broken one.
        assert!(
            // The whole phrase, not a bare 'm' — "resumed" contains one.
            app.status.contains("m starts autopilot"),
            "{tier:?}: resume must name what starts the driving: {}",
            app.status
        );
        // Resume must NOT attach: there is nothing to attach to (pause killed the pane, and
        // nothing relaunches it while the dial is off). A pending attach would drop the human
        // into a dead pane.
        assert!(app.pending_attach_loop.is_none() && app.pending_chat.is_none());
        // NO DAEMON, from either starting tier: the resumed row is Standard, and starting one
        // "for" it would drive every OTHER enabled project while doing nothing here.
        assert!(
            app.spawned_pmd.borrow().is_empty(),
            "{tier:?}: this test must not spawn a daemon"
        );
    }
}

#[test]
fn board_pause_control_toggles_between_pause_and_resume() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_tier(dir.path(), "bot", Tier::Standard);
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Board);
    app.registry_path = reg_path.clone();

    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    assert!(!enabled_on_disk(&reg_path, "bot"), "{}", app.status);
    assert!(matches!(app.mode, UiMode::Board));

    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    assert!(enabled_on_disk(&reg_path, "bot"), "{}", app.status);
    assert!(app.status.contains("resumed"), "{}", app.status);
    assert!(matches!(app.mode, UiMode::Board));
}

#[test]
fn resume_on_autopilot_reenables_the_row_and_ensures_the_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_tier(dir.path(), "bot", Tier::Autopilot);
    let mut registry = Registry::load(&reg_path).unwrap();
    registry.projects[0].enabled = false;
    registry.save(&reg_path).unwrap();
    let mut app = loop_app(&reg_path);
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.resume_session("bot", &root);

    assert!(Registry::load(&reg_path).unwrap().projects[0].enabled);
    assert!(
        app.status.contains("resumed on Autopilot")
            && app.status.contains("daemon already running"),
        "{}",
        app.status
    );
    drop(held);
}

#[test]
fn resume_reports_a_registry_save_failure() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut registry = Registry::load(&reg_path).unwrap();
    registry.projects[0].enabled = false;
    registry.save(&reg_path).unwrap();
    let original = std::fs::metadata(dir.path()).unwrap().permissions();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let mut app = loop_app(&reg_path);

    app.resume_session("bot", &root);
    std::fs::set_permissions(dir.path(), original).unwrap();

    assert!(app.status.contains("could not resume"), "{}", app.status);
    assert!(!Registry::load(&reg_path).unwrap().projects[0].enabled);
}

#[test]
fn pause_refuses_what_it_cannot_pause() {
    // Empty list: the recurring bug in this UI is a key that looks broken.
    let mut app = app_with(vec![], UiMode::Normal);
    app.status = String::new();
    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    assert!(app.status.contains("nothing is selected"), "{}", app.status);

    // ALREADY PAUSED: say which key lifts it rather than re-killing a dead pane.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_tier(dir.path(), "bot", Tier::Standard);
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path;
    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);
    assert!(
        app.status.contains("already paused") && app.status.contains("Enter"),
        "{}",
        app.status
    );
}

#[test]
fn lifecycle_helpers_report_corrupt_or_missing_registry_rows() {
    let dir = tempfile::tempdir().unwrap();
    let corrupt = dir.path().join("registry.json");
    std::fs::write(&corrupt, "{not-json").unwrap();
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = corrupt.clone();

    let err = app
        .set_row_enabled("bot", false)
        .expect_err("a corrupt registry must not be overwritten");
    assert!(err.contains("parse"), "{err}");
    assert_eq!(std::fs::read_to_string(&corrupt).unwrap(), "{not-json");

    let valid = dir.path().join("valid.json");
    Registry::default().save(&valid).unwrap();
    app.registry_path = valid;
    assert_eq!(
        app.set_row_enabled("ghost", true),
        Err("ghost is gone from the list".into())
    );

    app.resume_session("ghost", dir.path());
    assert!(app.status.contains("ghost is gone from the list"));
}

/// A CORRUPT registry is REPORTED, never read as empty: `unwrap_or_default` plus a save blanked
/// every row and persisted that. Nothing is written, and the file is left exactly as it was.
#[test]
fn pause_reports_a_registry_it_cannot_read() {
    let dir = tempfile::tempdir().unwrap();
    let corrupt = dir.path().join("registry.json");
    std::fs::write(&corrupt, "{not-json").unwrap();
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = corrupt.clone();

    app.pause_session();
    assert!(
        app.status.contains("could not read the list"),
        "{}",
        app.status
    );
    assert_eq!(std::fs::read_to_string(&corrupt).unwrap(), "{not-json");
}

/// A WRITE THAT FAILS says so and stops: a row reported as paused while still enabled would be
/// relaunched by pmd's next sweep.
#[test]
fn pause_reports_a_registry_it_cannot_write() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_agent_loop(dir.path(), "bot");
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path.clone();

    let original = std::fs::metadata(dir.path()).unwrap().permissions();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    app.pause_session();
    std::fs::set_permissions(dir.path(), original).unwrap();

    assert!(app.status.contains("could not pause"), "{}", app.status);
    assert!(
        Registry::load(&reg_path).unwrap().projects[0].enabled,
        "the row is still enabled, which is the honest state"
    );
}

#[test]
fn pause_reports_when_autopilot_state_is_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_tier(dir.path(), "bot", Tier::Autopilot);
    let config = ProjectPaths::for_session(&root, "bot").config();
    std::fs::write(&config, "{not-json").unwrap();
    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();

    app.pause_session();

    assert!(
        !enabled_on_disk(&reg_path, "bot"),
        "the row is still paused"
    );
    assert_eq!(pane.terminated().len(), 1, "the agent is still stopped");
    assert!(
        app.status.contains("autopilot could not be turned off"),
        "{}",
        app.status
    );
}

#[test]
fn pause_reports_when_the_agent_pane_cannot_be_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_tier(dir.path(), "bot", Tier::Standard);
    let pane = FakePane::default().with(|inner| inner.fail_terminate = true);
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();

    app.pause_session();

    assert!(
        !enabled_on_disk(&reg_path, "bot"),
        "the row is still paused"
    );
    assert_eq!(pane.terminated().len(), 1);
    assert!(
        app.status.contains("pane may still be up"),
        "{}",
        app.status
    );
}

#[test]
fn codex_restart_refuses_unreadable_liveness_and_dead_pane_probes() {
    for fail_dead_probe in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
        let mut registry = Registry::load(&reg_path).unwrap();
        registry.projects[0].engine = Some(Engine::Codex);
        registry.save(&reg_path).unwrap();
        let session = session_name("bot", &root);
        let pane = FakePane::live(&session, "").with(|inner| {
            inner.fail_alive = !fail_dead_probe;
            inner.fail_pane_dead = fail_dead_probe;
        });
        let mut app = app_with_driver(
            vec![agent_loop_view("bot")],
            UiMode::Normal,
            Box::new(pane.clone()),
        );
        app.registry_path = reg_path;

        app.restart_agent(&(None, "bot".into()));

        assert!(pane.terminated().is_empty());
        // THE SHARED WORDING, because `session_ops::restart` owns it now and says what the old
        // "agent left unchanged" only implied: the conversation is still where the human left it.
        assert!(
            app.status.contains("could not determine")
                && app
                    .status
                    .contains("not restarted, so the conversation is still in its pane"),
            "{}",
            app.status
        );
    }
}

#[test]
fn standard_restart_reports_a_terminate_failure_without_claiming_success() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let session = session_name("bot", &root);
    let pane = FakePane::live(&session, "").with(|inner| inner.fail_terminate = true);
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path;

    app.restart_agent(&(None, "bot".into()));

    assert_eq!(pane.terminated(), [session]);
    assert!(
        app.status.contains("could not stop the agent")
            && app.status.contains("kill-session failed"),
        "{}",
        app.status
    );
}

#[test]
fn removing_an_already_missing_row_is_honest_and_safe() {
    let dir = tempfile::tempdir().unwrap();
    let reg_path = dir.path().join("registry.json");
    Registry::default().save(&reg_path).unwrap();
    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("ghost")],
        UiMode::Confirming {
            instance: None,
            host: None,
            id: "ghost".into(),
            session: "pm-ghost".into(),
            what: Confirmable::Remove,
        },
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path;

    app.remove_project(&(None, "ghost".into()), "pm-ghost", None);

    assert_eq!(pane.terminated(), vec!["pm-ghost"]);
    assert!(matches!(app.mode, UiMode::Normal));
    assert!(app.status.contains("ghost is gone from the list"));
}

#[test]
fn begin_delete_on_agent_loop_enters_confirming() {
    // Closing an agent-loop session is the ONLY "done", so `d` must route
    // through the confirm gate — not the native "autonomous" refusal.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_agent_loop(dir.path(), "bot");
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path.clone();

    app.begin_delete();

    assert!(
        matches!(app.mode, UiMode::Confirming { .. }),
        "an agent-loop close asks for confirmation ({})",
        app.status
    );
    assert_eq!(
        Registry::load(&reg_path).unwrap().projects.len(),
        1,
        "nothing removed before confirming"
    );
}

#[test]
fn confirming_close_of_agent_loop_takes_the_row_and_its_session_state() {
    // Confirming the close drops the registry row AND the per-session
    // `sessions/<id>/` state (ledger/config/brief). It used to retain them, on the rule
    // that the human closes the session rather than the on-disk history — but nothing
    // can reach that history once the row is gone, and confirming the close IS the
    // human choosing. The confirmation names what it deletes.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let session_paths = ProjectPaths::for_session(&root, "bot");
    assert!(
        session_paths.pmstate().exists(),
        "precondition: ledger seeded"
    );
    assert!(
        session_paths.config().exists(),
        "precondition: config seeded"
    );
    assert!(session_paths.brief().exists(), "precondition: brief seeded");

    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path.clone();
    app.begin_delete();
    assert!(matches!(app.mode, UiMode::Confirming { .. }));
    // 'y' confirms; the carried session is the surviving `pmchat-…` (SURVIVE),
    // terminated best-effort on the test socket (a harmless no-op here).
    handle_key(&mut app, KeyCode::Char('y'), KeyModifiers::NONE);

    assert!(matches!(app.mode, UiMode::Normal));
    assert!(
        Registry::load(&reg_path).unwrap().projects.is_empty(),
        "the registry row is dropped on confirm"
    );
    assert!(
        !session_paths.state_dir().exists(),
        "the session's whole state subtree goes with the row: {}",
        session_paths.state_dir().display()
    );
    assert!(root.is_dir(), "the source tree is untouched");
}

#[test]
fn begin_delete_on_agent_loop_names_chat_session() {
    // SURVIVE: the chat REPL outlives a detach, so `d`'s confirm must carry the
    // deterministic pmchat- name so confirm→remove_project terminates the surviving
    // session (the OLD model left it empty because the chat was killed on return).
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut app = app_with(vec![agent_loop_view("bot")], UiMode::Normal);
    app.registry_path = reg_path;

    app.begin_delete();

    let UiMode::Confirming { id, session, .. } = &app.mode else {
        panic!("expected Confirming, got status {}", app.status);
    };
    assert_eq!(id, "bot");
    assert_eq!(*session, session_name("bot", &root));
}

// --- I1 (S6 r1): the one-tree guard rejects legacy interactive too -----------

/// Hold the daemon singleton flock for the duration of a test, so `ensure_daemon` sees a live daemon
/// and never spawns a real `pmd` — and `daemon_live()` reports `Up`.
fn hold_daemon_lock(reg_path: &Path, socket: &str) -> lease::ProjectLease {
    lease::try_acquire(&lease::daemon_lock_path(reg_path, socket))
        .unwrap()
        .expect("the daemon lock must be free in a scratch registry")
}

#[test]
fn r_on_a_standard_row_starts_the_agent_again_because_pmd_never_will() {
    // User: *"when i press r to restart, or enter after press p to pause. The main panel doesn't render
    // the session immediate … it should start the session and render it immediately"*.
    //
    // `r` ended by cycling the DAEMON and returning, which is the whole fix on an autopilot row — pmd
    // relaunches the agent within a sweep. On a STANDARD row `pmd_drives_row` is false BY DESIGN
    // (m15), so nothing was ever coming: the key killed the agent and left an empty pane.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let sp = ProjectPaths::for_session(&root, "bot");
    // A conversation the human has been working in — the thing a restart must RESUME, not replace.
    let mut l = AgentLoopState::fresh(Engine::Claude, Some(300), 1000);
    l.conversation_id = Some("conv-keep".into());
    job::save(&sp, &l).unwrap();

    let pane = FakePane::default(); // nothing alive: `r` has just killed it
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    let launches = pane.launches();
    assert_eq!(
        launches.len(),
        1,
        "`r` must bring the session back up itself: {launches:?}"
    );
    assert_eq!(
        launches[0].0,
        session_name("bot", &root),
        "…in the session name Enter re-attaches"
    );
    // RESUMED, not re-created: `--session-id` would start a NEW conversation and silently abandon the
    // one the human has been working in.
    assert!(
        launches[0].2.contains(&"--resume".to_string())
            && launches[0].2.contains(&"conv-keep".to_string()),
        "the restart must resume the existing conversation: {:?}",
        launches[0].2
    );
    let settings_at = launches[0]
        .2
        .iter()
        .position(|arg| arg == "--settings")
        .expect("a Standard pane must keep the turn hook needed after an Autopilot flip");
    assert!(
        launches[0].2[settings_at + 1].contains(sp.turn_signal().to_str().unwrap()),
        "turn hook must target this session: {:?}",
        launches[0].2
    );
    assert!(
        app.status.contains("started it"),
        "and say that it started: {}",
        app.status
    );
    drop(held);
}

#[test]
fn restarting_a_standard_session_never_replays_its_initial_message() {
    let dir = tempfile::tempdir().unwrap();
    let (registry, root) = reg_with_agent_loop(dir.path(), "bot");
    Registry::update(&registry, |reg| {
        reg.projects[0].initial_prompt = Some("do not replay me".into());
    })
    .unwrap();
    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = registry;
    app.initial_message_retries
        .insert("bot".into(), "do not replay me".into());

    app.resume_session("bot", &root);

    assert!(app.status.contains("resumed"), "{}", app.status);
    let launches = pane.launches();
    assert_eq!(launches.len(), 1);
    assert!(!launches[0].2.iter().any(|arg| arg == "do not replay me"));
    assert!(!app.initial_message_retries.contains_key("bot"));
}

#[test]
fn r_on_standard_codex_uses_the_recorded_id_when_the_live_probe_matches() {
    for model in [None, Some("openai.gpt-5.5")] {
        let dir = tempfile::tempdir().unwrap();
        let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
        let mut reg = Registry::load(&reg_path).unwrap();
        reg.projects[0].engine = Some(Engine::Codex);
        reg.projects[0].worker_model = model.map(str::to_string);
        reg.save(&reg_path).unwrap();
        let paths = ProjectPaths::for_session(&root, "bot");
        let mut ledger = AgentLoopState::fresh(Engine::Codex, Some(300), 1000);
        ledger.conversation_id = Some("11111111-2222-3333-4444-555555555555".into());
        job::save(&paths, &ledger).unwrap();

        let session = session_name("bot", &root);
        let pane = FakePane::with_codex_session(&session, "11111111-2222-3333-4444-555555555555");
        let mut app = app_with_driver(
            vec![agent_loop_view("bot")],
            UiMode::Normal,
            Box::new(pane.clone()),
        );
        app.registry_path = reg_path.clone();
        let held = hold_daemon_lock(&reg_path, &app.socket);

        app.restart_agent(&(None, "bot".into()));

        let expected = build_chat(
            Engine::Codex,
            "11111111-2222-3333-4444-555555555555",
            model,
            &paths.turn_signal(),
        );
        assert_eq!(pane.launches()[0].2, expected, "{model:?}");
        assert_eq!(pane.terminated(), vec![session]);
        drop(held);
    }
}

#[test]
fn r_on_standard_codex_captures_and_persists_the_live_exact_id_before_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].engine = Some(Engine::Codex);
    reg.projects[0].conversation_id = Some("ffffffff-eeee-4ddd-8ccc-bbbbbbbbbbbb".into());
    reg.save(&reg_path).unwrap();
    let paths = ProjectPaths::for_session(&root, "bot");
    job::save(
        &paths,
        &AgentLoopState::fresh(Engine::Codex, Some(300), 1000),
    )
    .unwrap();

    let session = session_name("bot", &root);
    let captured = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    let pane = FakePane::with_codex_session(&session, captured);
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    assert_eq!(
        pane.launches()[0].2,
        build_chat(Engine::Codex, captured, None, &paths.turn_signal())
    );
    assert_eq!(pane.terminated(), vec![session]);
    let saved = Registry::load(&reg_path).unwrap();
    assert_eq!(
        saved.projects[0].conversation_id.as_deref(),
        Some(captured),
        "pmtui must replace a stale registry seed before killing its only live source"
    );
    drop(held);
}

#[test]
fn r_on_standard_codex_refuses_to_kill_when_the_live_id_cannot_be_proven() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].engine = Some(Engine::Codex);
    reg.save(&reg_path).unwrap();
    let paths = ProjectPaths::for_session(&root, "bot");
    job::save(
        &paths,
        &AgentLoopState::fresh(Engine::Codex, Some(300), 1000),
    )
    .unwrap();

    let session = session_name("bot", &root);
    let pane = FakePane::codex_probe_fails(&session);
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    assert!(
        pane.terminated().is_empty(),
        "an unresumable Codex pane must be left alive"
    );
    assert!(pane.launches().is_empty());
    assert!(
        app.status.contains("could not identify")
            && app
                .status
                .contains("not restarted, so the conversation is still in its pane"),
        "{}",
        app.status
    );
    drop(held);
}

#[test]
fn autopilot_codex_restart_refuses_when_live_id_is_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].engine = Some(Engine::Codex);
    reg.save(&reg_path).unwrap();
    let paths = ProjectPaths::for_session(&root, "bot");
    let mut config: Config = state::read_json(&paths.config()).unwrap();
    config.autonomy = Tier::Autopilot;
    state::write_json_atomic(&paths.config(), &config).unwrap();

    let session = session_name("bot", &root);
    let pane = FakePane::live(&session, "");
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path;

    app.restart_agent(&(None, "bot".into()));

    assert!(pane.terminated().is_empty());
    assert!(pane.launches().is_empty());
    assert!(
        app.status
            .contains("could not identify the live Codex conversation")
            && app.status.contains("not restarted"),
        "{}",
        app.status
    );
}

#[test]
fn r_on_standard_codex_refuses_a_live_id_that_disagrees_with_the_ledger() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].engine = Some(Engine::Codex);
    reg.save(&reg_path).unwrap();
    let paths = ProjectPaths::for_session(&root, "bot");
    let mut ledger = AgentLoopState::fresh(Engine::Codex, Some(300), 1000);
    ledger.conversation_id = Some("11111111-2222-4333-8444-555555555555".into());
    job::save(&paths, &ledger).unwrap();

    let session = session_name("bot", &root);
    let pane = FakePane::with_codex_session(&session, "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee");
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    assert!(pane.terminated().is_empty());
    assert!(pane.launches().is_empty());
    assert!(
        app.status.contains("does not match ledger id")
            && app
                .status
                .contains("not restarted, so the conversation is still in its pane"),
        "{}",
        app.status
    );
    drop(held);
}

#[test]
fn r_on_a_dead_standard_codex_row_without_an_id_starts_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].engine = Some(Engine::Codex);
    reg.save(&reg_path).unwrap();
    let paths = ProjectPaths::for_session(&root, "bot");
    job::save(
        &paths,
        &AgentLoopState::fresh(Engine::Codex, Some(300), 1000),
    )
    .unwrap();

    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    assert_eq!(
        pane.launches()[0].2,
        build_codex_fresh_chat(None, &paths.turn_signal()),
        "no live conversation exists to preserve"
    );
    assert!(app.status.contains("restarted"), "{}", app.status);
    drop(held);
}

#[test]
fn r_on_a_codex_remain_on_exit_corpse_starts_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].engine = Some(Engine::Codex);
    reg.save(&reg_path).unwrap();
    let paths = ProjectPaths::for_session(&root, "bot");
    job::save(
        &paths,
        &AgentLoopState::fresh(Engine::Codex, Some(300), 1000),
    )
    .unwrap();

    let session = session_name("bot", &root);
    let pane = FakePane::live(&session, "").with(|inner| inner.pane_dead = true);
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    assert_eq!(
        pane.launches()[0].2,
        build_codex_fresh_chat(None, &paths.turn_signal())
    );
    assert_eq!(pane.terminated(), vec![session]);
    drop(held);
}

#[test]
fn r_on_an_autopilot_row_leaves_the_launch_to_pmd() {
    // The complement, and the reason the helper checks the dial rather than always launching: on a
    // driven row pmd relaunches the agent itself (~0.5s, measured with real tmux), and a second
    // launcher racing it on ONE conversation is the fork this codebase spends its locks preventing.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let sp = ProjectPaths::for_session(&root, "bot");
    set_tier(&sp, Tier::Autopilot);
    let mut l = AgentLoopState::fresh(Engine::Claude, Some(300), 1000);
    l.conversation_id = Some("conv-keep".into());
    job::save(&sp, &l).unwrap();

    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();

    app.restart_agent(&(None, "bot".into()));

    assert!(
        pane.launches().is_empty(),
        "pmtui must not race pmd for the launch on a driven row: {:?}",
        pane.launches()
    );
    assert!(
        !app.status.contains("started it"),
        "and must not claim a start it did not perform: {}",
        app.status
    );
}

#[test]
fn r_on_autopilot_refuses_to_touch_the_agent_when_pmd_does_not_stop() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let paths = ProjectPaths::for_session(&root, "bot");
    set_tier(&paths, Tier::Autopilot);
    let mut ledger = AgentLoopState::fresh(Engine::Claude, Some(300), 1000);
    ledger.conversation_id = Some("conv-keep".into());
    job::save(&paths, &ledger).unwrap();

    let session = session_name("bot", &root);
    let pane = FakePane::live(&session, "");
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.restart_agent(&(None, "bot".into()));

    assert!(pane.terminated().is_empty());
    assert!(pane.launches().is_empty());
    assert!(
        app.status.contains("could not stop pmd") && app.status.contains("left unchanged"),
        "{}",
        app.status
    );
    drop(held);
}

#[test]
fn enter_after_pause_starts_the_session_rather_than_only_re_enabling_the_row() {
    // `pause_session` KILLS the agent, so re-enabling the row on its own left a session with nothing
    // running in it — and on Standard nothing ever would. User: *"enter after press p to pause … it
    // should start the session and render it immediately"*.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let sp = ProjectPaths::for_session(&root, "bot");
    let mut l = AgentLoopState::fresh(Engine::Claude, Some(300), 1000);
    l.conversation_id = Some("conv-keep".into());
    job::save(&sp, &l).unwrap();
    // PAUSED, the state `p` leaves behind.
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].enabled = false;
    reg.save(&reg_path).unwrap();

    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    app.refresh();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.request_attach(); // Enter on a paused row resumes it

    let launches = pane.launches();
    assert_eq!(
        launches.len(),
        1,
        "resuming must actually start the session: {launches:?}"
    );
    assert!(
        launches[0].2.contains(&"conv-keep".to_string()),
        "on the conversation it was paused in: {:?}",
        launches[0].2
    );
    assert!(
        app.status.contains("resumed") && app.status.contains("started it"),
        "and the status must say both happened: {}",
        app.status
    );
    drop(held);
}

#[test]
fn enter_on_a_paused_row_with_a_ghost_conversation_id_creates_it_instead_of_resuming_a_dead_session()
 {
    // The dream-poster bug: a Standard row was paused with a recorded `conversation_id` whose
    // claude transcript is GONE — a ghost id pmd seeded that never became a real conversation
    // on disk. `--resume <ghost>` opens claude into a dead/empty session, so pressing Enter to
    // resume it "did nothing". The daemon's own launch probes claude's `projects/` and CREATES
    // a confidently-absent id instead; the manual pmtui resume must do the same, re-establishing
    // the recorded id as a real conversation with `--session-id` rather than `--resume`.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let sp = ProjectPaths::for_session(&root, "bot");
    let mut l = AgentLoopState::fresh(Engine::Claude, Some(300), 1000);
    l.conversation_id = Some("ghost-conv".into());
    job::save(&sp, &l).unwrap();
    // PAUSED, the state `p` leaves behind.
    let mut reg = Registry::load(&reg_path).unwrap();
    reg.projects[0].enabled = false;
    reg.save(&reg_path).unwrap();

    // A claude home whose `projects/` dir EXISTS but holds no transcript for `ghost-conv`
    // under this root's slug ⇒ the probe answers `Some(false)` (confidently absent) ⇒ CREATE.
    let claude_home = dir.path().join("claude-home");
    std::fs::create_dir_all(claude_home.join("projects")).unwrap();

    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("bot")],
        UiMode::Normal,
        Box::new(pane.clone()),
    );
    app.registry_path = reg_path.clone();
    app.claude_home = Some(claude_home);
    app.refresh();
    let held = hold_daemon_lock(&reg_path, &app.socket);

    app.request_attach(); // Enter on a paused row resumes it

    let launches = pane.launches();
    assert_eq!(
        launches.len(),
        1,
        "resuming a paused row must still start the session: {launches:?}"
    );
    // CREATED on the recorded id (re-establishing it), NOT `--resume`d into a dead session.
    assert_eq!(
        launches[0].2,
        build_chat_create(
            Engine::Claude,
            "ghost-conv",
            None,
            &ProjectPaths::for_session(&root, "bot").turn_signal(),
        ),
        "a ghost conversation id must be CREATED with --session-id, not --resume'd: {:?}",
        launches[0].2
    );
    assert!(
        !launches[0].2.contains(&"--resume".to_string()),
        "must not --resume a transcript that does not exist: {:?}",
        launches[0].2
    );
    drop(held);
}

/// A HUMAN'S SESSION STATE GOES WITH ITS ROW, same as a job's. It used to be kept, on the rule
/// that no machine decides a human's work is finished — but the row leaving the list is the
/// human deciding, and what stayed behind was unreachable: the dashboard lists registry rows, so
/// nothing could open that ledger or resume that conversation again.
#[test]
fn removing_a_human_session_takes_its_own_state_and_leaves_its_neighbour() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "mine");
    let gone = ProjectPaths::for_session(&root, "mine");
    let neighbour = ProjectPaths::for_session(&root, "other");
    for paths in [&gone, &neighbour] {
        std::fs::create_dir_all(paths.state_dir()).unwrap();
        std::fs::write(paths.brief(), "the goal").unwrap();
    }
    // Project-level state, which belongs to the folder rather than to either session.
    let project = ProjectPaths::new(&root);
    std::fs::write(project.state_dir().join("registry-ish.json"), "{}").unwrap();

    let mut app = app_with_driver(
        vec![agent_loop_view("mine")],
        UiMode::Normal,
        Box::new(FakePane::default()),
    );
    app.registry_path = reg_path;
    app.remove_project(&(None, "mine".into()), &session_name("mine", &root), None);

    assert!(
        !gone.state_dir().exists(),
        "the removed session's state is gone: {}",
        gone.state_dir().display()
    );
    assert!(
        neighbour.brief().is_file(),
        "a sibling session in the same folder is untouched"
    );
    assert!(
        project.state_dir().join("registry-ish.json").is_file(),
        "project-level state is untouched"
    );
    assert!(root.is_dir(), "the source tree is untouched");
}

/// THE LAST SESSION TAKES THE FOLDER WITH IT. With the subtree gone, `.project-state/sessions/`
/// and `.project-state/` were left behind as empty directories in a tree the human never asked
/// us to write in. They go by `remove_dir`, which REFUSES a non-empty directory — so the test
/// above (a sibling, and project-level state) keeps the folder without this needing to know what
/// is in it. Deleting the whole folder on a confirm would take a sibling's state with it.
#[test]
fn removing_the_last_session_leaves_no_state_folder_behind() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "only");
    let paths = ProjectPaths::for_session(&root, "only");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    std::fs::write(paths.brief(), "the goal").unwrap();
    let state = root.join(agent_manager::state::STATE_DIR);
    assert!(state.is_dir(), "premise: there is a folder to remove");

    let mut app = app_with_driver(
        vec![agent_loop_view("only")],
        UiMode::Normal,
        Box::new(FakePane::default()),
    );
    app.registry_path = reg_path;
    app.remove_project(&(None, "only".into()), &session_name("only", &root), None);

    assert!(
        !state.exists(),
        "{} outlived the only session in it",
        state.display()
    );
    assert!(root.is_dir(), "the source tree is untouched");
}

// ---- resume touches the shared daemon only when the row is driven ---------------------

/// `ensure_daemon` IS NOT A PROBE — it spawns a detached pmd and takes the machine-global owner
/// lease. Starting one "for" a Standard row would drive every OTHER enabled project while doing
/// nothing here, and leave a daemon where the project deliberately has none. `restart_agent` obeys
/// this three lines away (`cycle_daemon.then(..)`); folding `resume_session` onto
/// `session_ops::resume` dropped it, because the gate lived in the CALLER and not in the helper I
/// was diffing against. Found by review, with this test. The sibling rule for `r` is pinned by
/// `restarting_a_standard_row_leaves_the_shared_daemon_alone`.
#[test]
fn resuming_a_standard_row_leaves_the_shared_daemon_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (registry, root) = reg_with_agent_loop(dir.path(), "bot");
    std::fs::create_dir_all(&root).unwrap();
    let pane = FakePane::default();
    let mut app = app_with_driver(vec![], UiMode::Normal, Box::new(pane));
    app.registry_path = registry.clone();
    let lock = agent_manager::lease::daemon_lock_path(&registry, &app.socket);
    assert!(!lock.exists(), "precondition");

    app.resume_session("bot", &root);

    assert!(
        !lock.exists(),
        "ensure_daemon ran for a STANDARD row: {} exists; status={}",
        lock.display(),
        app.status
    );
}

/// A LIVE AGENT IS NOT AN AUTOPILOT RESUME. The live-pane guard returned `started: None`, which
/// already means "pmd owns the launch and was woken", so the caller read it as the Autopilot arm
/// and a Standard row with a surviving pane reported "resumed on Autopilot" plus a pmd diagnostic.
/// `Resumed::already_running` is the third state that overloading cost. Reachable in the field
/// because `pause`'s pane kill is best-effort and says so ("paused, but its pane may still be up").
#[test]
fn resuming_a_live_standard_row_never_reports_an_autopilot_resume() {
    let dir = tempfile::tempdir().unwrap();
    let (registry, root) = reg_with_agent_loop(dir.path(), "bot");
    std::fs::create_dir_all(&root).unwrap();
    let session = session_name("bot", &root);
    let pane = FakePane::live(&session, "> still working");
    let mut app = app_with_driver(vec![], UiMode::Normal, Box::new(pane));
    app.registry_path = registry;

    app.resume_session("bot", &root);

    assert!(
        !app.status.contains("Autopilot;"),
        "a Standard row with a live pane reported an Autopilot resume: {}",
        app.status
    );
}

/// EVERY RESUME STATUS ARM, and the side effect two of them perform. Inline in `resume_session`
/// three of these were dead to the entire suite — review proved it by replacing their bodies with
/// `unreachable!()` and watching all 1371 tests pass. `a_resume_outcome_names_the_family_of_every_arm`
/// pins `Resumed::outcome`, which is a DIFFERENT function and asserts neither the wording nor the
/// clearing of the un-submitted first Message. That gap was the honest content of my claim that the
/// warning arm had been "pinned separately"; it had not. See `docs/decisions.md`.
#[test]
fn every_resume_status_arm_is_worded_and_clears_the_first_message_when_it_started() {
    use crate::app::StandardStart;
    use crate::session_ops::{Done, Refusal, Resumed};

    let resumed = |started, woken, already_running| Resumed {
        done: Done::Changed,
        started,
        woken,
        already_running,
    };
    let mut app = app_with(vec![], UiMode::Normal);

    // 1. a refusal that already names the row is passed through, not double-prefixed.
    let s = app.resume_status(
        "bot",
        Err(Refusal::Terminal("bot is still being created".into())),
        None,
    );
    assert_eq!(s, "bot is still being created", "no prefix: {s}");

    // 2. one that does not name the row gets the prefix.
    let s = app.resume_status(
        "bot",
        Err(Refusal::Terminal("the list is corrupt".into())),
        None,
    );
    assert_eq!(s, "could not resume bot: the list is corrupt");

    // 3. started cleanly — and the un-submitted first Message is DROPPED, so resume never
    //    replays it.
    app.initial_message_retries
        .insert("bot".into(), "must not replay".into());
    let s = app.resume_status(
        "bot",
        Ok(resumed(Some(StandardStart::Running), Ok(()), false)),
        None,
    );
    assert!(s.contains("resumed") && s.contains("started it"), "{s}");
    assert!(
        !app.initial_message_retries.contains_key("bot"),
        "retry cleared"
    );

    // 4. THE WARNING ARM: the agent IS running, so this reads as started — and it clears the
    //    retry too, which a test of `Resumed::outcome` cannot see.
    app.initial_message_retries
        .insert("bot".into(), "must not replay".into());
    let s = app.resume_status(
        "bot",
        Ok(resumed(
            Some(StandardStart::RunningWithWarning(
                "conversation id unrecorded".into(),
            )),
            Ok(()),
            false,
        )),
        None,
    );
    assert!(s.contains("started it, but"), "{s}");
    assert!(s.contains("unrecorded"), "the warning must survive: {s}");
    assert!(
        !app.initial_message_retries.contains_key("bot"),
        "a running agent clears the retry even with a warning"
    );

    // 5. NOT started: the row is enabled and the human is told why nothing runs. The retry is
    //    KEPT, because the first Message was never delivered.
    app.initial_message_retries
        .insert("bot".into(), "still pending".into());
    let s = app.resume_status(
        "bot",
        Ok(resumed(
            Some(StandardStart::NotStarted("tmux is gone".into())),
            Ok(()),
            false,
        )),
        None,
    );
    assert!(s.contains("could not start it: tmux is gone"), "{s}");
    assert!(
        app.initial_message_retries.contains_key("bot"),
        "nothing ran, so the un-submitted Message is kept"
    );

    // 6. a LIVE agent, left alone — and never called Autopilot, which overloading
    //    `started: None` did.
    let s = app.resume_status("bot", Ok(resumed(None, Ok(()), true)), None);
    assert!(s.contains("already running"), "{s}");
    assert!(
        !s.contains("Autopilot"),
        "a live Standard row is not on Autopilot: {s}"
    );

    // 7. driven with nothing to wake: `woken`'s own words, which must not read as success.
    let s = app.resume_status(
        "bot",
        Ok(resumed(None, Err("no pmd is running there".into()), false)),
        None,
    );
    assert_eq!(s, "no pmd is running there");
    assert!(!s.contains("resumed"), "it did not come back: {s}");
}

/// THE WINDOW IS `d` -> `y`, AND IT NEEDS NO FAR HOST. `pmtui-codex` measured this at 814659a with
/// no ssh and no dispatch: open the real delete confirmation, let the row be removed and recreated
/// at the same id and root, press `y`, and the REPLACEMENT died — its driver recorded the
/// termination and its state directory was gone. Nothing derivable told the two apart, because
/// `session_name` is a pure function of `(id, root)` and an ordinary create leaves
/// `conversation_id` `None`.
#[test]
fn confirming_a_removal_after_the_row_was_replaced_kills_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "alpha");
    // The row as the human sees it: stamped, like every row after startup.
    Registry::lease(&reg_path)
        .unwrap()
        .migrate_instance_ids()
        .unwrap();
    let confirmed = Registry::load(&reg_path).unwrap().projects[0]
        .instance_id
        .clone()
        .expect("the row is stamped");

    // Between `d` and `y`: the same address, a different session.
    Registry::update(&reg_path, |reg| {
        reg.projects[0].instance_id = Some("a-different-session".into());
    })
    .unwrap();
    let replacement = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(replacement.state_dir()).unwrap();
    std::fs::write(replacement.brief(), "the replacement's goal").unwrap();

    let pane = FakePane::default();
    let mut app = app_with_driver(
        vec![agent_loop_view("alpha")],
        UiMode::Normal,
        Box::new(pane),
    );
    app.registry_path = reg_path.clone();
    app.message_drafts.insert(
        (None, "alpha".into()),
        crate::tests::msg_buf("prose I typed"),
    );

    app.remove_project(
        &(None, "alpha".into()),
        &session_name("alpha", &root),
        Some(&confirmed),
    );

    assert!(
        app.status.contains("changed nothing") || app.status.contains("identity changed"),
        "it says the removal did not happen: {}",
        app.status
    );
    assert_eq!(
        Registry::load(&reg_path).unwrap().projects.len(),
        1,
        "the replacement row is still listed"
    );
    assert!(
        replacement.brief().is_file(),
        "the replacement's state survives"
    );
    // A MISMATCH IS NO AUTHORITY TO DISCARD TYPED TEXT: the session the draft belongs to exists.
    assert_eq!(
        app.message_drafts
            .get(&(None, "alpha".into()))
            .map(|d| d.text().to_string()),
        Some("prose I typed".to_string()),
        "the draft survives a refusal"
    );
}

/// A CONFIRMATION THAT CAPTURED NOTHING against a row that now carries a token is STALE, and it is
/// a different fact from a row with no token at all — one wants reopening, the other wants the
/// migration. `session_ops` cannot tell them apart, because a caller with nothing to compare passes
/// `None`, which is what asking for no guard also looks like.
#[test]
fn confirming_a_removal_opened_before_the_migration_refuses_and_says_to_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "alpha");
    Registry::lease(&reg_path)
        .unwrap()
        .migrate_instance_ids()
        .unwrap();
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    std::fs::write(paths.brief(), "the goal").unwrap();

    let mut app = app_with_driver(
        vec![agent_loop_view("alpha")],
        UiMode::Normal,
        Box::new(FakePane::default()),
    );
    app.registry_path = reg_path.clone();
    app.message_drafts.insert(
        (None, "alpha".into()),
        crate::tests::msg_buf("prose I typed"),
    );

    // What a confirmation opened before the stamp carries.
    app.remove_project(&(None, "alpha".into()), &session_name("alpha", &root), None);

    assert!(
        app.status.contains("reopen the confirmation"),
        "it says what to do, and asks for no migration: {}",
        app.status
    );
    assert!(paths.brief().is_file(), "the session is untouched");
    assert_eq!(
        app.message_drafts
            .get(&(None, "alpha".into()))
            .map(|d| d.text().to_string()),
        Some("prose I typed".to_string())
    );
}

/// AND AN UNSTAMPED ROW STILL CLOSES. The guard is requested by the token, so a registry no
/// migration has reached keeps working exactly as it did — which is what makes the startup stamp a
/// convenience rather than a flag day.
#[test]
fn removing_a_row_that_carries_no_instance_still_works() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "alpha");
    let paths = ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    std::fs::write(paths.brief(), "the goal").unwrap();

    let mut app = app_with_driver(
        vec![agent_loop_view("alpha")],
        UiMode::Normal,
        Box::new(FakePane::default()),
    );
    app.registry_path = reg_path.clone();
    app.remove_project(&(None, "alpha".into()), &session_name("alpha", &root), None);

    assert!(
        app.status.contains("removed"),
        "it removed the row: {}",
        app.status
    );
    assert!(Registry::load(&reg_path).unwrap().projects.is_empty());
    assert!(!paths.state_dir().exists());
}
