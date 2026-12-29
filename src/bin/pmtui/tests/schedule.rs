use super::*;
use crate::app::schedule::{ScheduleForm, load_schedules, update_schedules};
use agent_manager::scheduler::{ScheduleEntry, schedules_path};
use ratatui::{Terminal, backend::TestBackend};

/// An app on the Scheduler with its registry in a scratch directory that also serves as a folder.
fn scheduler_app() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.registry_path = dir.path().join("registry.json");
    press(&mut app, KeyCode::Char('3'));
    (dir, app)
}

fn press(app: &mut App, code: KeyCode) {
    handle_key(app, code, KeyModifiers::NONE);
}

fn type_in(app: &mut App, text: &str) {
    text.chars().for_each(|c| press(app, KeyCode::Char(c)));
}

fn set_folder(app: &mut App, folder: &str) {
    let form = &mut app.schedule.form.as_mut().unwrap().form;
    form.dir = Field::from(folder);
    form.refresh_dir_completion();
}

/// `n`, then folder, time and task, then Enter.
fn create(app: &mut App, folder: &str, time: &str, task: &str) {
    press(app, KeyCode::Char('n'));
    set_folder(app, folder);
    press(app, KeyCode::Tab);
    type_in(app, time);
    press(app, KeyCode::Tab);
    type_in(app, task);
    press(app, KeyCode::Enter);
}

fn on_disk(app: &App) -> Vec<ScheduleEntry> {
    load_schedules(&app.registry_path).unwrap().entries
}

impl App {
    /// Whether any scheduled task on disk is enabled, which is what decides the daemon.
    fn on_disk_enabled(&self) -> bool {
        on_disk(self).iter().any(|entry| entry.enabled)
    }
}

fn selected_task(app: &App) -> &str {
    &app.schedule.selected_entry().unwrap().task
}

fn frame(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| render(f, app)).unwrap();
    screen_text(&terminal)
}

/// Three tasks, created out of time order.
fn three(app: &mut App, folder: &str) {
    create(app, folder, "18:30", "summarise the day");
    create(app, folder, "09:00", "triage the failures");
    create(app, folder, "12:00", "check the dependencies");
}

#[test]
fn the_empty_state_renders_at_80_and_100_columns() {
    let (_dir, app) = scheduler_app();
    for (width, height) in [(80, 24), (100, 28)] {
        let text = frame(&app, width, height);
        for want in [
            "SCHEDULER",
            "no scheduled tasks",
            "press n to add one",
            "New",
            "Back",
        ] {
            assert!(text.contains(want), "{width}: {want}: {text}");
        }
        // Nothing to act on, so nothing is offered.
        for absent in ["Edit", "Delete", "On/off"] {
            assert!(!text.contains(absent), "{width}: {absent}: {text}");
        }
    }
}

#[test]
fn a_new_task_is_written_and_listed() {
    let (dir, mut app) = scheduler_app();
    let folder = dir.path().canonicalize().unwrap();
    create(
        &mut app,
        dir.path().to_str().unwrap(),
        "09:05",
        "triage the failures",
    );
    let entries = on_disk(&app);
    assert_eq!(entries.len(), 1, "saved entries: {}", app.status);
    assert_eq!(entries[0].folder, folder);
    assert_eq!(entries[0].at_sod, 9 * 3600 + 5 * 60);
    assert_eq!(entries[0].task, "triage the failures");
    assert!(entries[0].enabled);
    assert!(app.schedule.form.is_none(), "the form closes");
    let text = frame(&app, 100, 28);
    for want in [
        "09:05",
        "on",
        "triage the failures",
        "TASK",
        "FOLDER",
        "Edit",
        "Delete",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
}

#[test]
fn the_list_is_in_time_order_and_shortens_the_folder_when_narrow() {
    let (dir, mut app) = scheduler_app();
    let folder = dir
        .path()
        .join("a-rather-long-parent-directory-name/project");
    std::fs::create_dir_all(&folder).unwrap();
    three(&mut app, folder.to_str().unwrap());
    let text = frame(&app, 100, 28);
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {text}"))
    };
    assert!(
        at("09:00") < at("12:00") && at("12:00") < at("18:30"),
        "{text}"
    );
    assert!(
        text.contains("name/project"),
        "the path's tail at 100: {text}"
    );
    let narrow = frame(&app, 64, 20);
    assert!(narrow.contains("project"), "{narrow}");
    assert!(!narrow.contains("name/project"), "basename only: {narrow}");
}

#[test]
fn a_bad_field_is_refused_by_name_and_keeps_the_form() {
    let (dir, mut app) = scheduler_app();
    let here = dir.path().to_str().unwrap().to_string();
    for (folder, time, task, why) in [
        ("", "09:00", "x", "name a folder"),
        (here.as_str(), "9am", "x", "is not a time"),
        (here.as_str(), "09:00", "  ", "describe the task"),
        ("/nonexistent/nowhere", "09:00", "x", "is not a folder"),
    ] {
        create(&mut app, folder, time, task);
        assert!(app.status.contains(why), "{why}: {}", app.status);
        assert!(status_is_failure(&app.status), "drawn as a failure");
        assert!(app.schedule.form.is_some(), "{why}: the form stays");
        press(&mut app, KeyCode::Esc);
        assert!(
            app.status.is_empty(),
            "{why}: the refusal leaves with the form"
        );
    }
    assert!(
        !schedules_path(&app.registry_path).exists(),
        "nothing written"
    );
}

#[test]
fn the_folder_row_uses_the_directory_completer() {
    let (dir, mut app) = scheduler_app();
    std::fs::create_dir(dir.path().join("alpha")).unwrap();
    let base = format!("{}/al", dir.path().display());
    press(&mut app, KeyCode::Char('n'));
    set_folder(&mut app, &base);
    press(&mut app, KeyCode::Right);
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(
        form.dir.as_str(),
        format!("{}/alpha/", dir.path().display())
    );
    // A picked candidate takes Enter before the form does, and Esc leaves the pick first.
    set_folder(&mut app, &base);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Esc);
    assert!(app.schedule.form.is_some(), "Esc drops the pick only");
    press(&mut app, KeyCode::Down);
    let status = app.status.clone();
    press(&mut app, KeyCode::Enter);
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert!(form.dir.ends_with("/alpha/"), "{}", form.dir.as_str());
    assert_eq!(app.status, status, "Enter did not submit");
}

#[test]
fn a_tilde_folder_is_expanded() {
    let (_dir, mut app) = scheduler_app();
    create(&mut app, "~", "09:00", "x");
    let home = std::env::var_os("HOME").unwrap();
    assert_eq!(
        on_disk(&app)[0].folder,
        std::fs::canonicalize(home).unwrap()
    );
    assert!(frame(&app, 100, 28).contains("  ~"), "home reads as ~");
}

#[test]
fn form_keys_move_the_caret_and_the_field_and_a_paste_lands() {
    let (_dir, mut app) = scheduler_app();
    press(&mut app, KeyCode::Char('n'));
    let field = |app: &App| app.schedule.form.as_ref().unwrap().form.field;
    press(&mut app, KeyCode::BackTab);
    assert_eq!(field(&app), ScheduleForm::TASK);
    handle_paste(&mut app, "bcd");
    press(&mut app, KeyCode::Home);
    type_in(&mut app, "a");
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Left);
    handle_key(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(form.goal.as_str(), "ab");
    assert!(!app.should_quit, "a chord is swallowed by the form");
    press(&mut app, KeyCode::Up);
    assert_eq!(field(&app), ScheduleForm::TIME);
    press(&mut app, KeyCode::Down);
    assert_eq!(field(&app), ScheduleForm::TASK);
    assert!(
        frame(&app, 100, 28).contains("HH:MM"),
        "the empty time says its shape"
    );
}

#[test]
fn e_edits_the_selected_task_in_place() {
    let (dir, mut app) = scheduler_app();
    three(&mut app, dir.path().to_str().unwrap());
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char(' '));
    let before = on_disk(&app);
    let id = app.schedule.selected.clone().unwrap();
    press(&mut app, KeyCode::Char('e'));
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(form.name.as_str(), "09:00");
    assert_eq!(form.goal.as_str(), "triage the failures");
    assert!(frame(&app, 100, 28).contains("Edit scheduled task"));
    press(&mut app, KeyCode::Tab);
    for _ in 0..5 {
        press(&mut app, KeyCode::Backspace);
    }
    type_in(&mut app, "23:00");
    press(&mut app, KeyCode::Enter);
    let after = on_disk(&app);
    assert_eq!(after.len(), before.len(), "edited, not added");
    let edited = after.iter().find(|e| e.id == id).unwrap();
    assert_eq!(edited.at_sod, 23 * 3600);
    assert!(!edited.enabled, "an edit keeps it off");
    assert_eq!(
        app.schedule.selected.as_deref(),
        Some(id.as_str()),
        "cursor follows"
    );
}

#[test]
fn saving_an_edit_of_a_task_deleted_elsewhere_does_not_bring_it_back() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    press(&mut app, KeyCode::Char('e'));
    update_schedules(&app.registry_path, |s| s.entries.clear()).unwrap();
    press(&mut app, KeyCode::Enter);
    assert!(on_disk(&app).is_empty());
    assert!(app.status.contains("was deleted"), "{}", app.status);
}

#[test]
fn d_deletes_only_after_y_and_lands_on_the_neighbour() {
    let (dir, mut app) = scheduler_app();
    three(&mut app, dir.path().to_str().unwrap());
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Char('d'));
    let text = frame(&app, 100, 28);
    assert!(text.contains("Delete the 12:00 daily task?"), "{text}");
    assert!(
        app.top_hits.borrow().is_empty(),
        "no tab is clickable under it"
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(on_disk(&app).len(), 3, "Enter cancels");
    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(on_disk(&app).len(), 2);
    assert_eq!(selected_task(&app), "summarise the day");
    // The last row hands the cursor back up.
    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(selected_task(&app), "triage the failures");
}

#[test]
fn space_turns_the_selected_task_off_and_on() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    press(&mut app, KeyCode::Char(' '));
    assert!(!on_disk(&app)[0].enabled);
    assert!(frame(&app, 100, 28).contains("09:00  off"));
    press(&mut app, KeyCode::Char(' '));
    assert!(on_disk(&app)[0].enabled);
}

#[test]
fn movement_keys_walk_the_list_and_clamp_at_the_ends() {
    let (dir, mut app) = scheduler_app();
    three(&mut app, dir.path().to_str().unwrap());
    let (first, mid, last) = (
        "triage the failures",
        "check the dependencies",
        "summarise the day",
    );
    for (key, want) in [
        (KeyCode::Home, first),
        (KeyCode::Up, first),
        (KeyCode::Down, mid),
        (KeyCode::Char('j'), last),
        (KeyCode::Char('j'), last),
        (KeyCode::Char('k'), mid),
        (KeyCode::PageDown, last),
        (KeyCode::PageUp, first),
        (KeyCode::End, last),
    ] {
        press(&mut app, key);
        assert_eq!(selected_task(&app), want, "{key:?}");
    }
    // Reopening the tab keeps the row by id.
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(selected_task(&app), last);
}

#[test]
fn a_corrupt_file_is_reported_and_never_overwritten() {
    let (dir, mut app) = scheduler_app();
    let path = schedules_path(&app.registry_path);
    std::fs::write(&path, "not json").unwrap();
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('3'));
    let text = frame(&app, 100, 28);
    assert!(text.contains("could not read schedules"), "{text}");
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    assert!(app.status.contains("could not save"), "{}", app.status);
    assert!(app.schedule.form.is_some(), "what was typed survives");
    assert_eq!(std::fs::read_to_string(path).unwrap(), "not json");
}

#[test]
fn a_held_write_lease_refuses_the_write() {
    let (_dir, app) = scheduler_app();
    let path = schedules_path(&app.registry_path);
    let held = agent_manager::lease::try_acquire(&agent_manager::lease::write_lock_path(&path))
        .unwrap()
        .unwrap();
    let error = update_schedules(&app.registry_path, |_| {}).unwrap_err();
    assert!(
        error.to_string().contains("another process is writing"),
        "{error}"
    );
    drop(held);
}

#[test]
fn keybar_clicks_run_the_same_handlers_as_the_keys() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    frame(&app, 100, 28);
    let codes: Vec<KeyCode> = app.key_hits.borrow().iter().map(|h| h.code).collect();
    for code in [
        KeyCode::Char('n'),
        KeyCode::Char('e'),
        KeyCode::Char('d'),
        KeyCode::Char(' '),
        KeyCode::Esc,
    ] {
        assert!(codes.contains(&code), "{code:?}: {codes:?}");
    }
}

#[test]
fn unbound_keys_and_chords_change_nothing_on_the_list_or_the_form() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    let before = on_disk(&app);
    handle_key(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    assert!(app.schedule.confirm.is_none(), "a chord is not `d`");
    press(&mut app, KeyCode::Char('z'));
    assert!(matches!(app.mode, UiMode::Schedule));
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::PageUp);
    let open = app.schedule.form.as_ref().unwrap();
    assert_eq!(open.form.field, ScheduleForm::FOLDER);
    assert_eq!(on_disk(&app), before);
}

#[test]
fn two_and_zero_leave_for_the_other_views() {
    let (_dir, mut app) = scheduler_app();
    press(&mut app, KeyCode::Char('2'));
    assert!(matches!(app.mode, UiMode::Board));
    press(&mut app, KeyCode::Char('3'));
    press(&mut app, KeyCode::Char('0'));
    assert!(matches!(app.mode, UiMode::Settings { .. }));
}

#[test]
fn a_tiny_terminal_says_so_instead_of_drawing_the_list() {
    let (_dir, app) = scheduler_app();
    let text = frame(&app, MIN_W - 1, MIN_H - 1);
    assert!(text.contains("too small"), "{text}");
    assert!(!text.contains("SCHEDULER"), "{text}");
}

#[test]
fn a_folder_under_home_reads_from_the_tilde() {
    let (dir, mut app) = scheduler_app();
    std::fs::create_dir(dir.path().join("proj")).unwrap();
    let folder = dir.path().join("proj");
    create(&mut app, folder.to_str().unwrap(), "09:00", "x");
    app.schedule.home = Some(dir.path().canonicalize().unwrap());
    let text = frame(&app, 100, 28);
    assert!(text.contains("~/proj"), "{text}");
}

#[test]
fn the_form_draws_the_ghost_the_candidates_and_the_focused_time_hint() {
    let (dir, mut app) = scheduler_app();
    std::fs::create_dir(dir.path().join("alpha")).unwrap();
    let row = |text: &str, label: &str| {
        let at = text
            .find(label)
            .unwrap_or_else(|| panic!("{label}: {text}"));
        text[at..].chars().take(60).collect::<String>()
    };
    press(&mut app, KeyCode::Char('n'));
    set_folder(&mut app, &format!("{}/al", dir.path().display()));
    let text = frame(&app, 100, 28);
    assert!(row(&text, "Folder").contains("/alpha/"), "ghost: {text}");

    // Two candidates share `al`, so there is no ghost and both are listed.
    std::fs::create_dir(dir.path().join("alps")).unwrap();
    set_folder(&mut app, &format!("{}/a", dir.path().display()));
    set_folder(&mut app, &format!("{}/al", dir.path().display()));
    let text = frame(&app, 100, 28);
    for want in ["/alpha/", "/alps/", "complete"] {
        assert!(text.contains(want), "{want}: {text}");
    }
    press(&mut app, KeyCode::Down);
    let text = frame(&app, 100, 28);
    assert!(text.contains("enter take"), "{text}");

    press(&mut app, KeyCode::Tab);
    let text = frame(&app, 100, 28);
    assert!(text.contains("_ HH:MM"), "{text}");
}

/// SAVING A TASK STARTS pmd, NOT THE NEXT DASHBOARD.
///
/// pmd is the only thing that fires an entry, so a human who writes their first task and walks away
/// got nothing at all that day: the daemon was ensured at startup only. Measured on a scratch socket
/// before this, where the chain worked solely because the schedules file already existed when the
/// dashboard opened.
/// -> `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
#[test]
fn saving_a_task_ensures_the_daemon_and_an_all_off_list_does_not() {
    let (dir, mut app) = scheduler_app();
    let lock = agent_manager::lease::daemon_lock_path(&app.registry_path, &app.socket);
    // Holding the socket owner makes `ensure_daemon` answer AlreadyRunning instead of spawning a
    // real pmd, so this observes the CALL without starting a process.
    let _held = agent_manager::lease::try_acquire(&agent_manager::lease::socket_owner_lock_path(
        &app.socket,
    ))
    .unwrap();

    create(&mut app, dir.path().to_str().unwrap(), "09:00", "sweep");

    assert_eq!(on_disk(&app).len(), 1, "{}", app.status);
    assert!(
        lock.exists(),
        "the save reached ensure_daemon, which opens the daemon lock"
    );

    // And a list with nothing enabled asks for no daemon: a fresh registry, so a fresh lock path.
    let (dir2, mut off) = scheduler_app();
    let lock_off = agent_manager::lease::daemon_lock_path(&off.registry_path, &off.socket);
    create(&mut off, dir2.path().to_str().unwrap(), "09:00", "sweep");
    assert!(lock_off.exists(), "the create ensured it");
    std::fs::remove_file(&lock_off).unwrap();
    press(&mut off, KeyCode::Char(' '));

    assert!(
        !off.on_disk_enabled(),
        "the only task is off: {}",
        off.status
    );
    assert!(
        !lock_off.exists(),
        "turning the last task off must not ensure a daemon"
    );
}

/// A SECOND DASHBOARD'S EDIT IS NOT OVERWRITTEN BY A FIELD THIS ONE NEVER TOUCHED.
///
/// `pmtui-codex` drove two real `App` instances over one schedule file: "A saved a new task; B's
/// time-only save restored the ORIGINAL task." The write lease serialises the writes, so nothing is
/// torn, but an edit assigned all three fields from a form that was opened before A's change. The
/// lease cannot fix that: it is a lost update, not a race.
/// -> `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
#[test]
fn a_time_only_edit_keeps_another_dashboards_new_task_text() {
    let (dir, mut b) = scheduler_app();
    let folder = dir.path().to_str().unwrap().to_string();
    create(&mut b, &folder, "09:00", "the original task");

    // A SECOND dashboard on the SAME file, which is what two terminals are.
    let mut a = app_with(Vec::new(), UiMode::Normal);
    a.registry_path = b.registry_path.clone();
    press(&mut a, KeyCode::Char('3'));

    // B opens the form while the task still reads "the original task".
    press(&mut b, KeyCode::Char('e'));
    // A changes the TASK and saves, after B's form is already open.
    press(&mut a, KeyCode::Char('e'));
    let form = &mut a.schedule.form.as_mut().unwrap().form;
    form.goal = Field::from("the task A wants");
    press(&mut a, KeyCode::Enter);
    assert_eq!(on_disk(&a)[0].task, "the task A wants", "{}", a.status);

    // B now changes only the TIME and saves.
    let form = &mut b.schedule.form.as_mut().unwrap().form;
    form.name = Field::from("18:30");
    press(&mut b, KeyCode::Enter);

    let after = on_disk(&b);
    assert_eq!(after.len(), 1, "{}", b.status);
    assert_eq!(after[0].at_sod, 18 * 3600 + 30 * 60, "B's time landed");
    assert_eq!(
        after[0].task, "the task A wants",
        "and B's stale form did NOT put the old task text back"
    );
}

/// A LOCK THAT WILL NOT OPEN REFUSES THE WRITE. Proceeding unlocked is the one outcome that loses
/// another dashboard's edit with nothing said about it.
#[test]
fn a_lock_that_cannot_be_opened_refuses_the_write() {
    let (dir, mut app) = scheduler_app();
    let folder = dir.path().to_str().unwrap().to_string();
    create(&mut app, &folder, "09:00", "sweep");
    // A DIRECTORY where the lock file belongs, so `OpenOptions::open` cannot open it at all. The
    // create above already made the lock FILE, so it has to go first.
    let lock = agent_manager::lease::write_lock_path(&schedules_path(&app.registry_path));
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir_all(&lock).unwrap();

    press(&mut app, KeyCode::Char(' '));

    assert!(
        app.status.contains("could not"),
        "the refusal is reported: {}",
        app.status
    );
    assert!(
        on_disk(&app)[0].enabled,
        "and the task is untouched, not half-written"
    );
}
