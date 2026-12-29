use super::*;
use agent_manager::clock::local_day_index;
use agent_manager::state::Schedule;
use ratatui::{Terminal, backend::TestBackend};

fn press(app: &mut App, code: KeyCode) {
    handle_key(app, code, KeyModifiers::NONE);
}

fn type_in(app: &mut App, text: &str) {
    text.chars().for_each(|c| press(app, KeyCode::Char(c)));
}

fn drawn(app: &App, width: u16, height: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| render(f, app)).unwrap();
    terminal
}

fn screen(app: &App, width: u16, height: u16) -> String {
    screen_text(&drawn(app, width, height))
}

fn scheduled(id: &str, at_sod: u32, task: &str) -> ProjectView {
    let mut v = autopilot_loop_view(id);
    v.schedule = Some(Schedule {
        at_sod,
        task: task.into(),
    });
    v
}

/// A one-row app over a real registry, so `t` reads and writes a real `config.json`.
fn on_disk(dir: &Path) -> (App, ProjectPaths) {
    let (reg_path, root) = reg_with_agent_loop(dir, "alpha");
    let mut app = app_with(Vec::new(), UiMode::Schedule);
    app.registry_path = reg_path;
    app.refresh();
    (app, ProjectPaths::for_session(&root, "alpha"))
}

fn saved(paths: &ProjectPaths) -> Option<Schedule> {
    state::read_json::<Config>(&paths.config())
        .unwrap()
        .schedule
}

#[test]
fn four_tabs_are_drawn_and_settings_stays_last() {
    let mut app = app_with(vec![agent_loop_view("s0")], UiMode::Schedule);
    let terminal = drawn(&app, 100, 28);
    let top = screen_rows(&terminal)[0].0.clone();
    let at: Vec<usize> = ["1  Sessions", "2  Tasks", "3  Scheduler", "0  Settings"]
        .iter()
        .map(|tab| top.find(tab).unwrap_or_else(|| panic!("{tab}: {top}")))
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{top}");
    let codes: Vec<KeyCode> = app.top_hits.borrow().iter().map(|h| h.code).collect();
    assert_eq!(codes, ['1', '2', '3', '0'].map(KeyCode::Char));
    let active = styles_under_row(&terminal, "pmtui", "Scheduler").expect("the active tab");
    assert!(active[0].1.contains(Modifier::UNDERLINED), "{active:?}");
    for mode in [
        UiMode::Normal,
        UiMode::Board,
        UiMode::Settings {
            cursor: 0,
            open: None,
        },
    ] {
        app.mode = mode;
        press(&mut app, KeyCode::Char('3'));
        assert!(matches!(app.mode, UiMode::Schedule), "{:?}", app.mode);
    }
}

#[test]
fn the_view_shows_each_row_state_at_80_and_100_columns() {
    let mut fired = scheduled("done", 9 * 3600, "rotate logs\nsecond line");
    fired.schedule_fired_day = Some(local_day_index(
        SystemClock.now(),
        agent_manager::clock::local_utc_offset_secs(),
    ));
    let mut standard = scheduled("manual", 9 * 3600, "triage");
    standard.tier = Some(Tier::Standard);
    let mut far = agent_loop_view("far");
    far.host = Some("devbox".into());
    let app = app_with(
        vec![
            scheduled("nightly", 23 * 3600 + 59 * 60, "triage the queue"),
            fired,
            standard,
            autopilot_loop_view("empty"),
            far,
        ],
        UiMode::Schedule,
    );
    for (width, height) in [(80, 24), (100, 28)] {
        let text = screen(&app, width, height);
        println!("--- {width}x{height}\n{text}");
        for want in [
            "SCHEDULER",
            "Session",
            "Time",
            "Task",
            "State",
            "nightly",
            "23:59",
            "triage the queue",
            "next 23:59",
            "rotate logs",
            "day processed",
            "needs Autopilot (m)",
            "@devbox",
            "remote",
            "\u{2014}",
            "Back",
        ] {
            assert!(text.contains(want), "{width}: {want}: {text}");
        }
        assert!(!text.contains("second line"), "{text}");
    }
}

#[test]
fn the_state_column_tells_missed_next_and_job_apart() {
    let nine = scheduled("s0", 9 * 3600, "triage");
    let state = |v: &ProjectView, hour: i64| schedule_state(v, hour * 3600, 0).0;
    assert_eq!(state(&nine, 8), "next 09:00");
    assert_eq!(state(&nine, 9), "next 09:00", "due but not yet stamped");
    assert_eq!(state(&nine, 11), "missed today");
    let mut job = nine.clone();
    job.job = true;
    job.tier = Some(Tier::Standard);
    assert_eq!(state(&job, 8), "\u{2014}");
}

#[test]
fn a_disabled_row_never_reads_as_due_and_a_spent_day_claims_no_run() {
    let mut row = scheduled("s0", 9 * 3600, "triage");
    let state = |v: &ProjectView| schedule_state(v, 8 * 3600, 0).0;
    row.schedule_fired_day = Some(local_day_index(8 * 3600, 0));
    assert_eq!(state(&row), "day processed");
    row.enabled = false;
    assert_eq!(state(&row), "paused");
    row.tier = Some(Tier::Standard);
    assert_eq!(state(&row), "paused", "`m` would not start it");
    row.spawn_staged = true;
    assert_eq!(state(&row), "starting\u{2026}");
}

#[test]
fn t_on_a_remote_row_refuses_and_names_the_host() {
    let mut far = agent_loop_view("far");
    far.host = Some("devbox".into());
    let mut app = app_with(vec![far], UiMode::Schedule);
    let before = screen(&app, 100, 28).matches("@devbox").count();
    press(&mut app, KeyCode::Char('t'));
    assert!(matches!(app.mode, UiMode::Schedule), "{:?}", app.mode);
    let after = screen(&app, 100, 28);
    assert_eq!(after.matches("@devbox").count(), before + 1, "{after}");
}

#[test]
fn t_refuses_a_job_row_even_a_remote_one() {
    let mut job = agent_loop_view("kid");
    job.job = true;
    job.host = Some("devbox".into());
    let mut app = app_with(vec![job], UiMode::Schedule);
    press(&mut app, KeyCode::Char('t'));
    assert!(matches!(app.mode, UiMode::Schedule), "{:?}", app.mode);
    assert!(app.status.contains("is a job"), "{}", app.status);
}

#[test]
fn saving_writes_the_appointment_and_an_empty_submission_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, paths) = on_disk(dir.path());
    press(&mut app, KeyCode::Char('t'));
    type_in(&mut app, "09:00 triage the queue");
    let open = screen(&app, 80, 24);
    assert!(open.contains("Schedule \u{b7} alpha"), "{open}");
    press(&mut app, KeyCode::Enter);
    let want = Schedule {
        at_sod: 9 * 3600,
        task: "triage the queue".into(),
    };
    assert_eq!(saved(&paths), Some(want.clone()), "{}", app.status);
    assert!(app.status.contains("09:00"), "{}", app.status);
    assert_eq!(app.projects[0].schedule, Some(want.clone()), "refreshed");

    // Reopened on what is saved; Esc changes nothing.
    press(&mut app, KeyCode::Char('t'));
    assert!(screen(&app, 80, 24).contains("09:00 triage the queue"));
    press(&mut app, KeyCode::Esc);
    assert_eq!(saved(&paths), Some(want));

    press(&mut app, KeyCode::Char('t'));
    (0..40).for_each(|_| press(&mut app, KeyCode::Backspace));
    press(&mut app, KeyCode::Enter);
    assert_eq!(saved(&paths), None, "{}", app.status);
    assert!(app.status.contains("removed"), "{}", app.status);
    assert!(matches!(app.mode, UiMode::Schedule));
}

#[test]
fn a_bad_time_or_a_missing_task_keeps_the_field_and_says_hhmm() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, paths) = on_disk(dir.path());
    for text in ["9am triage", "25:00 triage", "09:00"] {
        press(&mut app, KeyCode::Char('t'));
        handle_paste(&mut app, text);
        press(&mut app, KeyCode::Enter);
        assert!(app.status.contains("HH:MM"), "{text}: {}", app.status);
        assert!(matches!(app.mode, UiMode::Scheduling { .. }), "{text}");
        press(&mut app, KeyCode::Esc);
    }
    assert_eq!(saved(&paths), None);
}

#[test]
fn a_write_that_cannot_happen_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (mut app, paths) = on_disk(dir.path());
    let parent = paths.config().parent().unwrap().to_path_buf();
    let open = |app: &mut App| {
        app.mode = UiMode::Schedule;
        press(app, KeyCode::Char('t'));
        type_in(app, "09:00 triage");
    };

    open(&mut app);
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o500)).unwrap();
    press(&mut app, KeyCode::Enter);
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(app.status.contains("could not save"), "{}", app.status);

    std::fs::write(paths.config(), "not json").unwrap();
    press(&mut app, KeyCode::Enter);
    assert!(app.status.contains("config unreadable"), "{}", app.status);

    app.registry_path = dir.path().join("gone.json");
    press(&mut app, KeyCode::Enter);
    assert!(app.status.contains("gone from the list"), "{}", app.status);
}

#[test]
fn t_refuses_what_it_cannot_open_and_a_remote_key_never_writes() {
    let mut app = app_with(Vec::new(), UiMode::Schedule);
    press(&mut app, KeyCode::Char('t'));
    assert!(app.status.contains("nothing is selected"), "{}", app.status);
    assert!(screen(&app, 80, 24).contains("no sessions"));
    assert!(screen(&app, 20, 5).contains("too small"));

    app.projects = vec![agent_loop_view("ghost")];
    app.registry_path = PathBuf::from("/nonexistent/registry.json");
    press(&mut app, KeyCode::Char('t'));
    assert!(app.status.contains("gone from the list"), "{}", app.status);

    let dir = tempfile::tempdir().unwrap();
    let (mut app, paths) = on_disk(dir.path());
    Registry::update(&app.registry_path, |reg| {
        reg.projects[0].forked_from = Some("parent".into());
        reg.projects[0].conversation_id = None;
    })
    .unwrap();
    press(&mut app, KeyCode::Char('t'));
    assert!(matches!(app.mode, UiMode::Schedule), "{:?}", app.mode);

    app.mode = UiMode::Scheduling {
        key: (Some("devbox".into()), "alpha".into()),
        input: Field::from("09:00 triage".to_string()),
    };
    press(&mut app, KeyCode::Enter);
    assert_eq!(saved(&paths), None);
}

#[test]
fn the_view_moves_the_selection_and_leaves_by_its_keys() {
    let rows = (0..3).map(|i| agent_loop_view(&format!("s{i}"))).collect();
    let mut app = app_with(rows, UiMode::Schedule);
    for (code, want) in [
        (KeyCode::Char('j'), 1),
        (KeyCode::Down, 2),
        (KeyCode::Char('k'), 1),
        (KeyCode::Up, 0),
        (KeyCode::PageDown, 2),
        (KeyCode::PageUp, 0),
        (KeyCode::End, 2),
        (KeyCode::Home, 0),
        (KeyCode::Char('x'), 0),
    ] {
        press(&mut app, code);
        assert_eq!(app.selected, want, "{code:?}");
    }
    handle_key(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL);
    assert!(matches!(app.mode, UiMode::Schedule), "a chord is not `t`");
    app.registry_path = PathBuf::from("/nonexistent/registry.json");
    press(&mut app, KeyCode::Char('m'));
    assert!(!app.status.is_empty(), "`m` reaches the mode dial");
    for (code, mode) in [
        (KeyCode::Char('1'), "Normal"),
        (KeyCode::Char('q'), "Normal"),
        (KeyCode::Esc, "Normal"),
        (KeyCode::Char('2'), "Board"),
        (KeyCode::Char('0'), "Settings"),
    ] {
        app.mode = UiMode::Schedule;
        press(&mut app, code);
        assert!(format!("{:?}", app.mode).starts_with(mode), "{code:?}");
    }
}

/// THE VIEW AND `due` AGREE ABOUT A SPENT DAY, AND `==` DID NOT.
///
/// `pmtui-codex` set the stamp to day 2 and the clock back to day 1 at 08:00, with a 09:00
/// appointment: the column read `next 09:00` while `schedule::due` returned `Idle` for that time
/// and every later one that day. The view promised a run that is suppressed.
/// -> `docs/decisions.md`, "a spent day is a high-water mark, and Autopilot is read at the stamp".
#[test]
fn a_day_the_stamp_already_passed_never_reads_as_upcoming() {
    let mut row = scheduled("s0", 9 * 3600, "triage");
    // Day 1 at 08:00, an hour before the appointment, with the stamp a day AHEAD of the clock.
    let now = 86_400 + 8 * 3600;
    row.schedule_fired_day = Some(local_day_index(now, 0) + 1);

    assert_eq!(
        schedule_state(&row, now, 0).0,
        "day processed",
        "a stamp at or beyond today is spent, exactly as `schedule::due` reads it"
    );
    assert_eq!(
        agent_manager::schedule::due(9 * 3600, row.schedule_fired_day, now, 0),
        agent_manager::schedule::Due::Idle,
        "and this is the relation the view has to match"
    );
}
