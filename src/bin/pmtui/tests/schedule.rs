use super::*;
use crate::app::schedule::{ScheduleForm, load_schedules, record_far, update_schedules};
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

/// A temp folder AS THE PRODUCT WILL STORE IT.
///
/// `resolve_folder` canonicalizes every folder it saves (`schedule_cli.rs`), and on macOS a
/// `tempfile` directory lives under `/var/…` whose real path is `/private/var/…`. So a test that
/// compared a stored folder against a bare `dir.path()` failed on EVERY macOS run and passed
/// everywhere else — the expectation was wrong, not the product. A no-op wherever the temp root is
/// already canonical.
/// → `docs/review-backlog.md`, "two Scheduler tests fail on every macOS run".
fn folder_of(dir: &tempfile::TempDir) -> String {
    std::fs::canonicalize(dir.path())
        .expect("a temp directory resolves")
        .display()
        .to_string()
}

/// ONE FRAME, as the real loop runs it: the key is handled, then everything the frame collects
/// afterwards. A delegated write is DISPATCHED by the key and answers separately, so a helper that
/// only pressed the key would leave every assertion looking at "sending to devbox…".
///
/// These tests run writes inline (`spawn_write` in `tests/mod.rs`), so the answer is already in the
/// slot by the time this collects it and nothing waits on a thread.
fn press(app: &mut App, code: KeyCode) {
    handle_key(app, code, KeyModifiers::NONE);
    app.drain_sent_writes();
}

fn chord(app: &mut App, code: KeyCode) {
    handle_key(app, code, KeyModifiers::CONTROL);
    app.drain_sent_writes();
}

fn type_in(app: &mut App, text: &str) {
    text.chars().for_each(|c| press(app, KeyCode::Char(c)));
}

/// Type WITHOUT draining, for a test that must hold a write in flight across the keystrokes.
///
/// `type_in` drains after every character, which lands the answer on the FIRST one. Worse, a
/// character that is also a key — `e` opens the edit form — then acts on the closed form, so the
/// test ends up asserting about a form it reopened by accident.
fn type_raw(app: &mut App, text: &str) {
    text.chars()
        .for_each(|c| handle_key(app, KeyCode::Char(c), KeyModifiers::NONE));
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

fn selected_task(app: &App) -> String {
    app.schedule_selection().unwrap().entry.task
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
    assert_eq!(entries[0].cron, "5 9 * * *");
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
        at("0 9 * * *") < at("0 12 * * *") && at("0 12 * * *") < at("30 18 * * *"),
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
    // BACKWARDS OFF THE FIRST ROW WRAPS TO THE LAST, which is the Model row now that the two
    // engine rows sit under Task.
    press(&mut app, KeyCode::BackTab);
    assert_eq!(field(&app), ScheduleForm::MODEL);
    press(&mut app, KeyCode::BackTab);
    assert_eq!(field(&app), ScheduleForm::AGENT);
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
    assert_eq!(field(&app), ScheduleForm::WHEN);
    press(&mut app, KeyCode::Down);
    assert_eq!(field(&app), ScheduleForm::TASK);
    assert!(
        frame(&app, 100, 28).contains("HH:MM or a cron rule"),
        "the empty When row offers both spellings"
    );
}

#[test]
fn e_edits_the_selected_task_in_place() {
    let (dir, mut app) = scheduler_app();
    three(&mut app, dir.path().to_str().unwrap());
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char(' '));
    let before = on_disk(&app);
    let id = app.schedule.selected.clone().unwrap().id;
    press(&mut app, KeyCode::Char('e'));
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(form.name.as_str(), "0 9 * * *", "the form holds the RULE");
    assert_eq!(form.goal.as_str(), "triage the failures");
    assert!(frame(&app, 100, 28).contains("Edit scheduled task"));
    press(&mut app, KeyCode::Tab);
    for _ in 0..("0 9 * * *".len()) {
        press(&mut app, KeyCode::Backspace);
    }
    // TYPED AS A TIME, which the form turns into the rule — the sugar has to survive the round trip
    // to the far host, because `--at` is what most people reach for.
    type_in(&mut app, "23:00");
    press(&mut app, KeyCode::Enter);
    let after = on_disk(&app);
    assert_eq!(after.len(), before.len(), "edited, not added");
    let edited = after.iter().find(|e| e.id == id).unwrap();
    assert_eq!(edited.cron, "0 23 * * *");
    assert!(!edited.enabled, "an edit keeps it off");
    assert_eq!(
        app.schedule
            .selected
            .as_ref()
            .map(|owner| owner.id.as_str()),
        Some(id.as_str()),
        "cursor follows"
    );
}

/// `^E` belongs to the Task row alone, and `^X^E` reaches it because `^X` is still swallowed.
#[test]
fn ctrl_e_queues_a_task_edit_on_the_task_row_only() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    press(&mut app, KeyCode::Char('e'));
    // Host is hidden with no configured host, so the form opens on Folder.
    chord(&mut app, KeyCode::Char('e'));
    assert!(
        app.pending_brief_edit.is_none(),
        "the Folder row has a completer, not an editor"
    );
    press(&mut app, KeyCode::Tab);
    chord(&mut app, KeyCode::Char('e'));
    assert!(
        app.pending_brief_edit.is_none(),
        "a rule is one short line — no editor"
    );
    press(&mut app, KeyCode::Tab);
    // The prose buffers' chord: `^X` is swallowed, then `^E` is the key that acts.
    chord(&mut app, KeyCode::Char('x'));
    chord(&mut app, KeyCode::Char('e'));
    let req = app
        .pending_brief_edit
        .as_ref()
        .expect("^X^E on the Task row queues an edit");
    assert_eq!(req.goal, "x", "seeded with what was typed");
    assert!(matches!(req.target, BriefEditTarget::ScheduleForm));
    assert!(
        frame(&app, 100, 28).contains("^E $EDITOR"),
        "the Task row's hint names the key"
    );
}

/// What comes back from `$EDITOR` lands in the Task field with the rest of the form untouched,
/// and neither a non-zero exit nor an empty save destroys what was typed.
#[test]
fn an_edited_task_returns_to_the_form_flattened_and_a_failure_keeps_it() {
    let (dir, mut app) = scheduler_app();
    let folder = folder_of(&dir);
    create(&mut app, &folder, "09:00", "triage");
    press(&mut app, KeyCode::Char('e'));
    let opened_with = app.schedule.form.as_ref().unwrap().opened_with.clone();
    let editing = app.schedule.form.as_ref().unwrap().editing.clone();
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);

    chord(&mut app, KeyCode::Char('e'));
    drain_pending_brief_edit(&mut app, |seed| {
        assert_eq!(seed, "triage");
        Ok(Some("read the\nfailures first".into()))
    });
    let open = app.schedule.form.as_ref().expect("the form stays open");
    assert_eq!(
        open.form.goal.as_str(),
        "read the failures first",
        "a one-line field takes one line"
    );
    assert_eq!(open.form.dir.as_str(), folder, "folder untouched");
    assert_eq!(open.form.name.as_str(), "0 9 * * *", "rule untouched");
    assert_eq!(open.opened_with, opened_with, "still the same open form");
    assert_eq!(open.editing, editing, "still editing the same task");
    assert_eq!(app.status, "task updated (2 lines joined into one)");

    // An empty save and a broken editor both leave the text alone.
    chord(&mut app, KeyCode::Char('e'));
    drain_pending_brief_edit(&mut app, |_| Ok(None));
    assert_eq!(app.status, "task unchanged (empty save keeps it)");
    chord(&mut app, KeyCode::Char('e'));
    drain_pending_brief_edit(&mut app, |_| anyhow::bail!("editor broke"));
    assert_eq!(app.status, "task editor failed: editor broke");
    assert_eq!(
        app.schedule.form.as_ref().unwrap().form.goal.as_str(),
        "read the failures first",
        "a failure never destroys what was typed"
    );

    // A one-line save says so without the join count.
    chord(&mut app, KeyCode::Char('e'));
    drain_pending_brief_edit(&mut app, |_| Ok(Some("read the failures first".into())));
    assert_eq!(app.status, "task updated");

    press(&mut app, KeyCode::Enter);
    assert_eq!(on_disk(&app).len(), 1, "edited, not added");
    assert_eq!(selected_task(&app), "read the failures first");

    // The form is gone by the time the editor returns: report it, do not panic.
    app.pending_brief_edit = Some(BriefEdit {
        goal: "x".into(),
        target: BriefEditTarget::ScheduleForm,
    });
    drain_pending_brief_edit(&mut app, |_| Ok(Some("late".into())));
    assert_eq!(app.status, "task not updated: the form closed");
    assert!(app.schedule.form.is_none(), "no form is reopened");
}

/// A SAVE MUST NOT REWRITE WHAT IT DID NOT CHANGE. The flattening used to run
/// `sanitize_control_bytes`, which collapses every whitespace run, so opening the editor on
/// `check "a  b"` and saving a byte-identical file edited the task.
#[test]
fn a_no_op_save_keeps_the_spaces_inside_the_line() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    app.schedule.form.as_mut().unwrap().form.goal = Field::from(r#"check "a  b""#.to_string());

    chord(&mut app, KeyCode::Char('e'));
    // What a `VISUAL=/bin/true` save returns: the seed, unchanged, with the editor's newline.
    drain_pending_brief_edit(&mut app, |seed| Ok(Some(format!("{seed}\n"))));
    assert_eq!(
        app.schedule.form.as_ref().unwrap().form.goal.as_str(),
        r#"check "a  b""#,
        "two spaces in, two spaces out"
    );
    assert_eq!(app.status, "task updated");
}

/// A buffer that cleans to nothing is an EMPTY SAVE. It used to report "task updated" and leave
/// the draft empty, so the next Enter refused with "describe the task" — the typed text gone.
#[test]
fn a_save_of_only_control_bytes_keeps_the_typed_task() {
    let (dir, mut app) = scheduler_app();
    let folder = dir.path().to_str().unwrap().to_string();
    create(&mut app, &folder, "09:00", "triage");
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);

    chord(&mut app, KeyCode::Char('e'));
    drain_pending_brief_edit(&mut app, |_| Ok(Some("\u{5}".into())));
    assert_eq!(app.status, "task unchanged (empty save keeps it)");
    assert_eq!(
        app.schedule.form.as_ref().unwrap().form.goal.as_str(),
        "triage",
        "a buffer of control bytes never empties the draft"
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(selected_task(&app), "triage", "and Enter still saves it");
}

/// REFUSED AT THE SAVE. An over-long task saved happily, pmd latched the day as spent, and the
/// broker then refused the request file for being over `spawn::MAX_REQUEST_BYTES`.
#[test]
fn an_over_long_save_is_refused_and_keeps_the_typed_task() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "triage");
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);

    chord(&mut app, KeyCode::Char('e'));
    let huge = "a".repeat(agent_manager::scheduler::MAX_TASK_BYTES + 1);
    drain_pending_brief_edit(&mut app, move |_| Ok(Some(huge)));
    assert!(
        app.status
            .starts_with("task not updated: the task is 4097 bytes"),
        "{}",
        app.status
    );
    assert_eq!(
        app.schedule.form.as_ref().unwrap().form.goal.as_str(),
        "triage",
        "the draft is what the human can still fix"
    );

    // And the same cap refuses a form the human typed into, not only an editor save.
    app.schedule.form.as_mut().unwrap().form.goal =
        Field::from("a".repeat(agent_manager::scheduler::MAX_TASK_BYTES + 1));
    press(&mut app, KeyCode::Enter);
    assert!(
        app.status
            .starts_with("could not save: the task is 4097 bytes"),
        "{}",
        app.status
    );
    assert_eq!(selected_task(&app), "triage", "nothing was written");
}

#[test]
fn saving_an_edit_of_a_task_deleted_elsewhere_does_not_bring_it_back() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    press(&mut app, KeyCode::Char('e'));
    update_schedules(&app.registry_path, |s| {
        s.entries.clear();
        true
    })
    .unwrap();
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
    assert!(
        text.contains("Delete the 0 12 * * * scheduled task?"),
        "{text}"
    );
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
    // THROUGH THE PRODUCT'S OWN LABEL, so the glyph cannot drift from what the cell draws.
    let off = agent_manager::attention::state_label(false);
    assert!(frame(&app, 100, 28).contains(&format!("0 9 * * *  {off}")));
    press(&mut app, KeyCode::Char(' '));
    assert!(on_disk(&app)[0].enabled);
    let on = agent_manager::attention::state_label(true);
    assert!(frame(&app, 100, 28).contains(&format!("0 9 * * *  {on}")));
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
    let error = update_schedules(&app.registry_path, |_| true).unwrap_err();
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
        // To the cell's border: a macOS temp folder is longer than any fixed count.
        text[at..].split('│').next().unwrap().to_string()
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
    assert!(text.contains("_ HH:MM or a cron rule"), "{text}");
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
    assert_eq!(after[0].cron, "30 18 * * *", "B's rule landed");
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

// ── The fleet: this machine's tasks, and every configured host's ────────────────────────────────
//
// The defect these pin was measured from the far side: a dashboard pointed at a host that HELD one
// scheduled entry showed `@devbox (11) · 1 need you` on tab 1 and `no scheduled tasks` on tab 3,
// with no host named anywhere — one screen mixing a fleet-wide count with a single-machine list.
// → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task".

use agent_manager::remote::{RemoteHost, RemoteSchedules, fleet::RemoteFleet};

/// A far entry as `schedule --list` prints one.
fn far_entry(id: &str, at_sod: u32, task: &str, enabled: bool) -> ScheduleEntry {
    ScheduleEntry {
        tz_offset_secs: None,
        id: id.into(),
        folder: PathBuf::from("/home/far/work/platform"),
        cron: agent_manager::scheduler::daily_at(at_sod),
        task: task.into(),
        agent: None,
        model: None,
        enabled,
    }
}

/// One host that answered with `entries`, read from the registry IT named.
fn listed(entries: Vec<ScheduleEntry>) -> RemoteSchedules {
    RemoteSchedules::Listed {
        last_runs: Default::default(),
        tz_offset_secs: None,
        registry: "/home/far/.config/pmd/registry.json".into(),
        entries,
    }
}

/// A host whose `ssh` is a STUB SCRIPT: it logs every remote command line, answers `--list` from
/// `list_doc`, and answers every write with `write_doc` and `code`. Nothing reaches a network.
fn stub_host(dir: &Path, list_doc: &str, write_doc: &str, code: i32) -> RemoteHost {
    // A PATH PER STUB, because a test that swaps one stub for another swaps it UNDER A LIVE READER.
    // A far listing runs on a thread, so re-`stub_host`ing the same filename let that thread exec
    // the next test phase's script — or a half-written one — and answer the first phase with the
    // second's document. That is the recorded Linux flake in
    // `an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success`: it
    // failed only in full runs, never alone, because only a full run is slow enough for the
    // listing thread to still be in flight at the swap.
    // → `docs/progress.md`, "one stub script, two stubs, one live reader".
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!("ssh-schedule-{n}"));
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$*\" in\n  *\"'--list'\"*) printf '%s\\n' '{list_doc}'; exit 0 ;;\nesac\n\
             printf '%s\\n' \"$*\" >> '{}'\nprintf '%s\\n' '{write_doc}'\nexit {code}\n",
            dir.join("sent.log").display()
        ),
    )
    .unwrap();
    make_executable(&path);
    RemoteHost {
        ssh: "far.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    }
}

/// What crossed to the far host, one line per invocation.
fn sent(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("sent.log")).unwrap_or_default()
}

/// A `schedule` document a far host answers a write with.
fn write_doc(detail: &str, pmd_ready: bool) -> String {
    format!(
        r#"{{"command":"schedule","verb":"edit","id":"sched-far","state":"done","changed":true,"pmd_ready":{pmd_ready},"detail":"{detail}"}}"#
    )
}

/// Give `app` one stubbed host that has already ANSWERED `entries` — the state one ask leaves
/// behind, seeded rather than waited for.
fn with_far(app: &mut App, dir: &Path, entries: Vec<ScheduleEntry>) {
    let host = stub_host(
        dir,
        r#"{"command":"schedule","state":"done"}"#,
        &write_doc("sched-far off", true),
        0,
    );
    app.remote = RemoteFleet::idle_for_test(vec![host]);
    record_far(&app.schedule.far, "far.invalid", "devbox", listed(entries));
}

/// The scheduler on a dashboard that knows one such host.
/// Every delegated write this app dispatches, HELD rather than run.
pub(super) type HeldWrites =
    std::sync::Arc<std::sync::Mutex<Vec<Box<dyn FnOnce() + Send + 'static>>>>;

/// Leave dispatched writes IN FLIGHT. The inline default answers instantly, which cannot show what
/// the dashboard does while a write is still out — the state the 40-second freeze used to occupy.
pub(super) fn hold_writes(app: &mut App) -> HeldWrites {
    let held: HeldWrites = Default::default();
    let sink = std::sync::Arc::clone(&held);
    app.spawn_write = Box::new(move |job| {
        if let Ok(mut jobs) = sink.lock() {
            jobs.push(job);
        }
    });
    held
}

/// Let every held write answer, as its thread would have.
pub(super) fn let_writes_answer(held: &HeldWrites) {
    let jobs: Vec<_> = held
        .lock()
        .map(|mut jobs| jobs.drain(..).collect())
        .unwrap_or_default();
    for job in jobs {
        job();
    }
}

fn held_count(held: &HeldWrites) -> usize {
    held.lock().map(|jobs| jobs.len()).unwrap_or(0)
}

fn fleet_app(entries: Vec<ScheduleEntry>) -> (tempfile::TempDir, App) {
    let (dir, mut app) = scheduler_app();
    with_far(&mut app, dir.path(), entries);
    (dir, app)
}

/// A SECOND SUBMIT FOR THE SAME ROW IS REFUSED, NOT QUEUED. The far lease orders ARRIVALS and not
/// keypresses, so two writes from one read can commit the FIRST intent and refuse the second as
/// stale — and for an absolute verb an old enable can arrive after a new disable and turn a task
/// back ON. `pmtui-codex` named this when it refuted my claim that the in-flight gate was cosmetic.
#[test]
fn a_second_write_to_the_same_row_is_refused_while_the_first_is_still_out() {
    let (_dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    let held = hold_writes(&mut app);

    press(&mut app, KeyCode::Char(' '));
    assert_eq!(held_count(&held), 1, "{}", app.status);
    assert!(app.status.contains("sending to devbox"), "{}", app.status);

    press(&mut app, KeyCode::Char(' '));

    assert_eq!(held_count(&held), 1, "nothing was dispatched twice");
    assert!(
        app.status.contains("still sending") && app.status.contains("devbox"),
        "it names the machine and says to read the list: {}",
        app.status
    );
}

/// TWO WRITES ANSWERING IN ONE FRAME BOTH REACH THE LOG. The status line holds one line, so one of
/// the two receipts can only be read in the log — and the frame's own `record_status` runs ONCE,
/// after the whole drain, which recorded only the last answer. A person who toggled two tasks could
/// not learn that one of them was refused.
#[test]
fn two_writes_answering_in_one_frame_both_reach_the_log() {
    let (dir, mut app) = scheduler_app();
    // A stub that names the row it answered about, so the two receipts are distinguishable — the
    // shared fixture answers one fixed detail, which `record_status` would collapse into one line
    // and so could not see this at all.
    let path = dir.path().join("ssh-two");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$*\" in\n  *\"'--list'\"*) printf '%s\\n' \
             '{{\"command\":\"schedule\",\"state\":\"done\"}}'; exit 0 ;;\nesac\n\
             printf '%s\\n' \"$*\" >> '{}'\n\
             case \"$*\" in\n  *\"'sched-two'\"*) id=sched-two ;;\n  *) id=sched-far ;;\nesac\n\
             printf '{{\"command\":\"schedule\",\"verb\":\"edit\",\"id\":\"%s\",\"state\":\"done\",\
             \"changed\":true,\"pmd_ready\":true,\"detail\":\"%s changed\"}}\\n' \"$id\" \"$id\"\n\
             exit 0\n",
            dir.path().join("sent.log").display()
        ),
    )
    .unwrap();
    make_executable(&path);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "far.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    }]);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(vec![
            far_entry("sched-far", 0, "sweep", true),
            far_entry("sched-two", 60, "other", true),
        ]),
    );

    let held = hold_writes(&mut app);
    press(&mut app, KeyCode::Char(' '));
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(held_count(&held), 2, "both are out: {}", app.status);

    let_writes_answer(&held);
    app.after_input(true);

    let logged = crate::tests::log_lines(&app);
    assert!(
        logged.iter().any(|line| line.contains("sched-far changed")),
        "the first row's receipt: {logged:?}"
    );
    assert!(
        logged.iter().any(|line| line.contains("sched-two changed")),
        "the second row's receipt: {logged:?}"
    );
}

/// ESC DISMISSES THE FORM, NEVER THE WRITE. A human who looks away is not cancelling a change that
/// is already on its way to another machine — nothing here can recall it, so pretending otherwise
/// would be the lie. The answer still arrives and still reports.
#[test]
fn dismissing_the_form_leaves_the_write_on_its_way() {
    let (_dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    let held = hold_writes(&mut app);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(held_count(&held), 1);

    press(&mut app, KeyCode::Esc);
    let_writes_answer(&held);
    app.drain_sent_writes();

    assert!(
        app.status.contains("devbox: sched-far off"),
        "the far host's own words still arrive: {}",
        app.status
    );
}

/// AND A LATE ANSWER CANNOT CLOSE A FORM IT IS NOT ABOUT. The write outlives the form that started
/// it; without a tag on each submission, an answer about the first would close the second and take
/// the draft in it with no warning.
#[test]
fn an_answer_about_an_earlier_form_does_not_close_a_later_one() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    let held = hold_writes(&mut app);

    // FORM ONE: edit the far row and submit it, leaving its write out.
    press(&mut app, KeyCode::Char('e'));
    assert!(app.schedule.form.is_some(), "{}", app.status);
    type_in(&mut app, " again");
    press(&mut app, KeyCode::Enter);
    assert_eq!(held_count(&held), 1, "{}", app.status);

    // FORM TWO: a different form, opened after the first was dismissed.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('n'));
    assert!(app.schedule.form.is_some(), "the second form is open");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, "a draft nobody answered about");

    let_writes_answer(&held);
    app.drain_sent_writes();

    let form = app
        .schedule
        .form
        .as_ref()
        .expect("the second form survives an answer about the first");
    assert!(
        form.form
            .goal
            .as_str()
            .contains("a draft nobody answered about"),
        "and keeps its draft: {:?}",
        form.form.goal.as_str()
    );
    let _ = dir;
}

/// THE LIST IS THE FLEET'S. One screen, every machine, each row naming its own.
#[test]
fn the_list_covers_this_machine_and_every_configured_host() {
    let (dir, mut app) = scheduler_app();
    create(
        &mut app,
        dir.path().to_str().unwrap(),
        "09:05",
        "triage the failures",
    );
    with_far(
        &mut app,
        dir.path(),
        vec![far_entry(
            "sched-far",
            7 * 3600 + 30 * 60,
            "nightly dependency sweep",
            true,
        )],
    );
    let rows = app.schedule_rows();
    assert_eq!(rows.len(), 2, "both machines' tasks");
    assert_eq!(rows[0].host, None, "this machine leads");
    assert_eq!(rows[1].host.as_deref(), Some("devbox"));
    assert_eq!(
        rows[1].owner.registry, "/home/far/.config/pmd/registry.json",
        "a far row carries the registry ITS host named"
    );
    let text = frame(&app, 100, 28);
    assert!(
        text.contains("SCHEDULER \u{b7} this machine and devbox"),
        "the tab says what it covers: {text}"
    );
    // The chip, COUNTED: one row from that host, one chip naming it.
    assert_eq!(text.matches("@devbox").count(), 1, "{text}");
    assert!(text.contains("here"), "a local row says so too: {text}");
    for want in ["nightly dependency sweep", "triage the failures", "HOST"] {
        assert!(text.contains(want), "{want}: {text}");
    }
}

/// UNKNOWN IS NOT EMPTY. A host that could not be read keeps every row it last listed, and the
/// screen says the rows are not fresh — in words that differ per failure.
#[test]
fn a_failed_answer_keeps_the_rows_and_never_reads_as_no_tasks() {
    let (_dir, app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    for (answer, want) in [
        (
            RemoteSchedules::Unreachable("connection refused".into()),
            "could not be reached (connection refused)",
        ),
        (RemoteSchedules::Unsupported, "needs a pmtui update"),
        (
            RemoteSchedules::Refused("no such registry".into()),
            "refused to list its tasks: no such registry",
        ),
    ] {
        record_far(&app.schedule.far, "far.invalid", "devbox", answer);
        assert_eq!(
            app.schedule_rows().len(),
            1,
            "the row it last listed stays: {want}"
        );
        let text = frame(&app, 100, 28);
        assert!(text.contains(want), "{want}: {text}");
        assert!(
            text.contains("sweep"),
            "and the task is still drawn: {text}"
        );
    }
    // And a host that genuinely has none says nothing of the kind.
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(Vec::new()),
    );
    let text = frame(&app, 100, 28);
    assert!(app.schedule_rows().is_empty(), "{text}");
    for absent in ["could not be reached", "needs a pmtui update", "refused"] {
        assert!(!text.contains(absent), "{absent}: {text}");
    }
    assert!(
        text.contains("no scheduled tasks on this machine and devbox"),
        "{text}"
    );
}

/// A HOST NOBODY HAS ASKED YET IS NOT A HOST WITH NOTHING. The first frame says it is asking,
/// exactly as `HostSnapshot::trouble` says "connecting".
#[test]
fn a_host_that_has_not_answered_yet_says_so_instead_of_nothing() {
    let (dir, mut app) = scheduler_app();
    app.remote =
        RemoteFleet::idle_for_test(vec![stub_host(dir.path(), "{}", &write_doc("x", true), 0)]);
    let text = frame(&app, 100, 28);
    assert!(text.contains("devbox: not asked yet"), "{text}");
}

/// AND THE EMPTY VIEW COUNTS ONLY THE MACHINES THAT ANSWERED. "no scheduled tasks on this machine
/// and devbox" one line above "its tasks are unknown" denies its own note in the same frame — seen
/// on a laptop against an unreachable host. The title still names the whole fleet, because that is
/// what the list COVERS; the sentence below is a CLAIM about what is there.
#[test]
fn the_empty_view_does_not_count_a_machine_it_could_not_ask() {
    let (dir, mut app) = scheduler_app();
    app.remote =
        RemoteFleet::idle_for_test(vec![stub_host(dir.path(), "{}", &write_doc("x", true), 0)]);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        RemoteSchedules::Unreachable("connection refused".into()),
    );

    let text = frame(&app, 100, 28);

    assert!(text.contains("its tasks are unknown"), "{text}");
    assert!(
        text.contains("no scheduled tasks on this machine"),
        "{text}"
    );
    assert!(
        !text.contains("no scheduled tasks on this machine and"),
        "a host that could not be asked is not part of the claim: {text}"
    );
    assert!(
        text.contains("SCHEDULER \u{b7} this machine and devbox"),
        "and the title still names the fleet it covers: {text}"
    );
}

/// TWO MACHINES MINT THE SAME ID, and that must not make one row answer for the other: the far
/// `Space` is delegated and this machine's namesake is untouched.
#[test]
fn an_id_two_machines_share_is_two_rows_and_the_far_one_is_delegated() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "mine");
    let shared = on_disk(&app)[0].id.clone();
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command":"schedule","state":"done"}"#,
        &write_doc("sched-far off", true),
        0,
    )]);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(vec![far_entry(&shared, 7 * 3600, "theirs", true)]),
    );
    let rows = app.schedule_rows();
    assert_eq!(rows.len(), 2, "one id, two owners, two rows");
    assert_ne!(rows[0].owner, rows[1].owner);

    press(&mut app, KeyCode::End);
    assert_eq!(selected_task(&app), "theirs", "the far row is selected");
    press(&mut app, KeyCode::Char(' '));

    assert!(
        on_disk(&app)[0].enabled,
        "this machine's namesake was NOT written: {}",
        app.status
    );
    assert!(
        sent(dir.path()).contains("'--disable'"),
        "the far host was asked instead: {}",
        sent(dir.path())
    );
}

/// EVERY FAR WRITE IS THAT HOST'S OWN `pmtui schedule`, under the registry the row was READ from,
/// and `Space` sends an ABSOLUTE enable or disable rather than a toggle.
#[test]
fn a_far_toggle_is_an_absolute_verb_on_the_registry_the_row_was_read_from() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    press(&mut app, KeyCode::Char(' '));
    let line = sent(dir.path());
    for want in [
        "'schedule'",
        "'--registry' '/home/far/.config/pmd/registry.json'",
        "'--socket' 'pmd'",
        "'--disable' 'sched-far'",
        "'--start-pmd'",
        "'--json'",
    ] {
        assert!(line.contains(want), "{want}: {line}");
    }
    assert!(!line.contains("'--toggle'"), "{line}");
    assert_eq!(app.status, "devbox: sched-far off", "its own words");

    // And the opposite state sends the opposite verb, never the same one twice.
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(vec![far_entry("sched-far", 0, "sweep", false)]),
    );
    press(&mut app, KeyCode::Char(' '));
    assert!(
        sent(dir.path()).contains("'--enable' 'sched-far'"),
        "{}",
        sent(dir.path())
    );
}

/// A FAR DELETE CARRIES WHAT THE PERSON SAW. The far host compares it under its own lease, so
/// removing a task somebody else has changed is refused rather than done.
#[test]
fn a_far_delete_sends_the_entry_as_it_was_shown_as_expect() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 9 * 3600, "sweep", true)]);
    press(&mut app, KeyCode::Char('d'));
    let text = frame(&app, 100, 28);
    assert!(text.contains("scheduled task on devbox"), "{text}");
    assert_eq!(
        text.matches("@devbox").count(),
        2,
        "row and overlay: {text}"
    );
    // The row changes UNDER the open confirmation; the write still carries what was shown.
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(vec![far_entry("sched-far", 9 * 3600, "changed", true)]),
    );
    press(&mut app, KeyCode::Char('y'));
    let line = sent(dir.path());
    assert!(line.contains("'--delete' 'sched-far'"), "{line}");
    assert!(
        line.contains(r#"\"task\":\"sweep\""#) || line.contains("\"task\":\"sweep\""),
        "--expect is the entry as it was READ, not as it now reads: {line}"
    );
}

/// A CREATE CARRIES A STABLE OPERATION ID, so a retry after a lost reply finds its own first
/// attempt instead of minting a second task.
#[test]
fn a_far_create_retries_under_the_same_op_id() {
    let (dir, mut app) = scheduler_app();
    // EXIT 1: the far side refused, so the form stays open and the human presses Enter again.
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command":"schedule","state":"done"}"#,
        r#"{"command":"schedule","verb":"create","id":"sched-x","state":"failed","changed":false,"pmd_ready":false,"detail":"/nope is not a folder on this host"}"#,
        1,
    )]);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(Vec::new()),
    );
    press(&mut app, KeyCode::Char('n'));
    // Aim it at the host: the Host row is drawn first, so Shift+Tab reaches it and `→` steps it.
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Tab);
    set_folder(&mut app, "/home/far/work/platform");
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, "07:30");
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, "sweep");
    press(&mut app, KeyCode::Enter);
    assert!(app.schedule.form.is_some(), "a refusal keeps the form");
    assert!(
        app.status.contains("is not a folder on this host"),
        "{}",
        app.status
    );
    press(&mut app, KeyCode::Enter);

    let log = sent(dir.path());
    let ops: Vec<&str> = log
        .lines()
        .filter_map(|line| line.split("'--op-id' '").nth(1))
        .filter_map(|rest| rest.split('\'').next())
        .collect();
    assert_eq!(ops.len(), 2, "two attempts: {log}");
    assert_eq!(ops[0], ops[1], "one operation id, so one task");
    // The folder and the time crossed as TYPED: the far host interprets both.
    let line = &log;
    assert!(
        line.contains("'--folder' '/home/far/work/platform'"),
        "{line}"
    );
    assert!(line.contains("'--cron' '30 7 * * *'"), "{line}");
    assert!(
        !line.contains("--expect"),
        "a create has nothing to expect: {line}"
    );
}

/// AN EDIT SENDS ONLY THE FIELDS THIS HUMAN TOUCHED, with `--expect` beside them — the same rule
/// the local save keeps, so a second dashboard's change to another field is not put back.
#[test]
fn a_far_edit_sends_only_what_changed_and_binds_it_to_what_was_read() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 7 * 3600, "sweep", true)]);
    press(&mut app, KeyCode::Char('e'));
    assert!(
        frame(&app, 100, 28).contains("Edit scheduled task @devbox"),
        "the overlay names its machine"
    );
    press(&mut app, KeyCode::Tab);
    for _ in 0..("0 9 * * *".len()) {
        press(&mut app, KeyCode::Backspace);
    }
    // TYPED AS A TIME, which the form turns into the rule — the sugar has to survive the round trip
    // to the far host, because `--at` is what most people reach for.
    type_in(&mut app, "23:00");
    press(&mut app, KeyCode::Enter);
    let line = sent(dir.path());
    assert!(line.contains("'--edit' 'sched-far'"), "{line}");
    assert!(line.contains("'--cron' '0 23 * * *'"), "{line}");
    assert!(
        !line.contains("'--task'"),
        "the task was not touched: {line}"
    );
    assert!(!line.contains("'--folder'"), "nor the folder: {line}");
    assert!(line.contains("'--expect'"), "{line}");
    assert!(app.schedule.form.is_none(), "the form closed");
}

/// SAVED IS NOT RUNNING. pmd is the only thing that fires a task, and a far host reports the two
/// apart — so a write that landed on a machine with no supervisor says so.
#[test]
fn a_far_write_with_no_pmd_there_says_nothing_will_fire_it() {
    let (dir, mut app) = scheduler_app();
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command":"schedule","state":"done"}"#,
        &write_doc("sched-far scheduled daily at 07:30", false),
        0,
    )]);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(vec![far_entry("sched-far", 0, "sweep", false)]),
    );
    press(&mut app, KeyCode::Char(' '));
    assert!(
        app.status
            .contains("no pmd runs there, so nothing will fire it"),
        "{}",
        app.status
    );
}

/// THE TWO ANSWERS A FAILED WRITE CAN HAVE ARE TOLD APART BY THE CONTRACT, never by the wording:
/// a pmtui too old to know `schedule` cannot print the discriminator, and ssh itself answers
/// nothing at all.
#[test]
fn an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    // An older build: exit 2 and a document this surface is not in.
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command":"schedule","state":"done"}"#,
        r#"{"command":"session","state":"usage_error","detail":"unknown argument \"schedule\""}"#,
        2,
    )]);
    press(&mut app, KeyCode::Char(' '));
    assert!(
        app.status.contains("needs a pmtui update"),
        "{}",
        app.status
    );

    // AND SSH'S OWN FAILURE SAYS SOMETHING ELSE ENTIRELY. This half was named in the doc comment
    // above and never asserted, which is how it came to share the older-build wording: a dropped
    // link is exit 255 with empty stdout, so it parsed as no document too. A far host cut the link
    // on 8 creates and found the entry already there on 7 of them, so "could not be reached" alone
    // invites a duplicate — the text has to send the reader back to the list.
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command":"schedule","state":"done"}"#,
        "",
        255,
    )]);
    press(&mut app, KeyCode::Char(' '));
    assert!(
        app.status.contains("the connection failed")
            && app.status.contains("may or may not have landed")
            && app.status.contains("read the list again"),
        "{}",
        app.status
    );
    assert!(
        !app.status.contains("needs a pmtui update"),
        "and it never sends a human to Settings for a network fault: {}",
        app.status
    );

    // AND A HOST REPOINTED UNDER AN OPEN CONFIRMATION REFUSES BY NAME. The confirmation captured
    // its owner, so there is a key to press for a machine this dashboard can no longer address —
    // and nothing local may be written for it.
    press(&mut app, KeyCode::Char('d'));
    app.remote = RemoteFleet::idle_for_test(Vec::new());
    assert!(
        frame(&app, 100, 28).contains("scheduled task on far"),
        "the confirmation still names the machine it would act on"
    );
    press(&mut app, KeyCode::Char('y'));
    assert!(
        app.status.contains("far.invalid is no longer configured"),
        "{}",
        app.status
    );
    assert!(on_disk(&app).is_empty(), "and nothing was written here");
}

/// EVERY CONFIGURED HOST IS A DESTINATION, including one that holds no task: the create form
/// offers the fleet, not the machines that happen to have a row.
#[test]
fn a_host_with_no_tasks_is_still_offered_as_a_destination() {
    let (_dir, mut app) = fleet_app(Vec::new());
    assert!(app.schedule_rows().is_empty(), "nothing scheduled anywhere");
    press(&mut app, KeyCode::Char('n'));
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(form.hosts, vec!["devbox".to_string()]);
    assert_eq!(form.host, None, "this machine, until the human steps it");
    // ←/→ step the machine; the Host row is drawn first, so Shift+Tab reaches it.
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Right);
    let text = frame(&app, 100, 28);
    assert!(
        text.contains("< devbox >"),
        "the Host row says where: {text}"
    );
    assert_eq!(
        app.schedule.form.as_ref().unwrap().form.host.as_deref(),
        Some("devbox")
    );
    // ←  steps back to this machine, and Space steps it on — the create form's own three keys.
    press(&mut app, KeyCode::Left);
    assert_eq!(app.schedule.form.as_ref().unwrap().form.host, None);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(
        app.schedule.form.as_ref().unwrap().form.host.as_deref(),
        Some("devbox"),
        "and Space is a step, not a typed space"
    );
}

/// THE ACTING KEYS ARE OFFERED FOR A FAR ROW TOO. The chips used to be gated on THIS machine's
/// cache, so a dashboard whose only tasks live elsewhere offered none of them.
#[test]
fn the_keybar_offers_edit_delete_and_on_off_when_only_a_host_has_tasks() {
    let (_dir, app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    let text = frame(&app, 100, 28);
    for want in ["Edit", "Delete", "On/off"] {
        assert!(text.contains(want), "{want}: {text}");
    }
}

/// A FAR FOLDER IS INTERPRETED OVER THERE. `n` aimed at a host seeds that machine's own path and
/// offers no completion from this machine's disk, because `~` and every directory here are this
/// machine's.
#[test]
fn a_far_create_takes_that_machines_folder_and_completes_nothing_from_this_disk() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    std::fs::create_dir(dir.path().join("alpha")).unwrap();
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Char('n'));
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(
        form.host.as_deref(),
        Some("devbox"),
        "aimed at the far row's machine"
    );
    assert_eq!(
        form.dir.as_str(),
        "/home/far/work/platform",
        "its own folder, not this machine's working directory"
    );
    set_folder(&mut app, &format!("{}/al", dir.path().display()));
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert!(
        form.dir_ghost().is_none() && form.dir_option_paths().is_empty(),
        "nothing here completes a path over there"
    );
    assert!(
        !frame(&app, 100, 28).contains("complete"),
        "and no key is offered for it"
    );
}

/// THE ASK IS OFF THE RENDER PATH AND THE ANSWER LANDS WITHOUT A COLLECTION STEP — the one leg a
/// seeded map cannot cover, driven through a real process on a stub `ssh`.
#[test]
fn opening_the_tab_asks_each_host_on_its_own_thread() {
    let (dir, mut app) = scheduler_app();
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command": "schedule", "verb": "list", "id": "", "state": "done", "changed": false, "pmd_ready": true, "detail": "1 scheduled task", "registry": "/far/registry.json", "entries": [{"id": "sched-far", "folder": "/home/far/work", "at_sod": 27000, "task": "nightly sweep", "enabled": true}]}"#,
        &write_doc("x", true),
        0,
    )]);
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('3'));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.schedule.far("far.invalid").listed.is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let far = app.schedule.far("far.invalid");
    assert!(!far.asking, "the ask finished");
    let (registry, entries) = far.listed.expect("the host answered");
    assert_eq!(registry, "/far/registry.json");
    assert_eq!(entries.len(), 1);
    assert_eq!(app.schedule_rows()[0].owner.registry, "/far/registry.json");
    assert!(frame(&app, 100, 28).contains("nightly sweep"));
}

/// A FAR EDIT CARRIES EVERY FIELD THAT MOVED, and none when nothing did — the far `--edit` refuses
/// a verb with no field, so an unchanged save must never cross at all.
#[test]
fn a_far_edit_sends_every_field_that_moved_and_nothing_when_none_did() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 7 * 3600, "sweep", true)]);
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.status, "nothing changed", "and nothing crossed");
    assert!(sent(dir.path()).is_empty(), "{}", sent(dir.path()));

    press(&mut app, KeyCode::Char('e'));
    set_folder(&mut app, "/home/far/work/relay");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, " harder");
    press(&mut app, KeyCode::Enter);
    let line = sent(dir.path());
    assert!(line.contains("'--folder' '/home/far/work/relay'"), "{line}");
    assert!(line.contains("'--task' 'sweep harder'"), "{line}");
    assert!(!line.contains("'--at'"), "the time did not move: {line}");
}

/// AN EDIT THAT MOVES THE FOLDER WRITES THE NEW ONE — on this machine, where the path is resolved
/// here.
#[test]
fn a_local_edit_that_moves_the_folder_writes_the_new_one() {
    let (dir, mut app) = scheduler_app();
    let moved = dir.path().join("moved");
    std::fs::create_dir(&moved).unwrap();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "x");
    press(&mut app, KeyCode::Char('e'));
    set_folder(&mut app, moved.to_str().unwrap());
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        on_disk(&app)[0].folder,
        moved.canonicalize().unwrap(),
        "{}",
        app.status
    );
}

/// A CREATE AIMED AT A MACHINE THIS DASHBOARD CANNOT ADDRESS KEEPS THE FORM AND SAYS WHICH: a
/// label two hosts share is a guess, a label nothing carries is gone, and a host that has not
/// answered has not named the file to write in.
#[test]
fn a_create_aimed_at_an_unaddressable_host_keeps_the_form_and_names_it() {
    let (dir, mut app) = scheduler_app();
    let aim = |app: &mut App| {
        press(app, KeyCode::Char('n'));
        press(app, KeyCode::BackTab);
        press(app, KeyCode::Right);
        press(app, KeyCode::Tab);
        set_folder(app, "/home/far/work/platform");
        press(app, KeyCode::Tab);
        type_in(app, "07:30");
        press(app, KeyCode::Tab);
        type_in(app, "sweep");
    };
    // THE HOST HAS NOT ANSWERED: no registry was named, so there is no file to write in.
    let host = stub_host(dir.path(), "{}", &write_doc("x", true), 0);
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    aim(&mut app);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.status.contains("devbox has not answered yet"),
        "{}",
        app.status
    );
    assert!(app.schedule.form.is_some(), "the form stays");

    // TWO HOSTS, ONE LABEL: picking would be picking a machine for the human.
    let mut twin = host.clone();
    twin.ssh = "other.invalid".into();
    app.remote = RemoteFleet::idle_for_test(vec![host, twin]);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.status.contains("2 hosts are labelled \"devbox\""),
        "{}",
        app.status
    );

    // AND NO HOST AT ALL CARRIES IT.
    app.remote = RemoteFleet::idle_for_test(Vec::new());
    press(&mut app, KeyCode::Enter);
    assert!(
        app.status.contains("devbox is no longer configured"),
        "{}",
        app.status
    );
    assert!(
        !schedules_path(&app.registry_path).exists(),
        "and nothing was written here"
    );
}

/// AN SSH THAT CANNOT EVEN START IS NOT A WRITE THAT FAILED. Nothing is known about the far file,
/// so the status sends the human back to the list rather than inviting another attempt.
#[test]
fn a_far_write_whose_ssh_cannot_run_says_to_read_the_list_again() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    let mut host = stub_host(dir.path(), "{}", &write_doc("x", true), 0);
    host.ssh_bin = dir.path().join("no-such-ssh").display().to_string();
    app.remote = RemoteFleet::idle_for_test(vec![host]);
    press(&mut app, KeyCode::Char(' '));
    assert!(
        app.status
            .contains("devbox: could not be reached — read the list again"),
        "{}",
        app.status
    );
}

#[test]
fn the_scheduler_overlays_draw_no_words_in_the_pages_quiet_ink() {
    let (dir, mut app) = scheduler_app();
    let folder = dir.path().to_string_lossy().into_owned();
    let check = |app: &App, shows: &str| {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal.draw(|f| render(f, app)).unwrap();
        assert!(screen_text(&terminal).contains(shows), "{shows} is open");
        assert_eq!(theming::ghost_words(&terminal), "", "{shows}");
    };
    press(&mut app, KeyCode::Char('n'));
    set_folder(&mut app, &folder);
    check(&app, "New scheduled task");
    press(&mut app, KeyCode::Tab);
    check(&app, "HH:MM");
    app.schedule.form.as_mut().unwrap().form.hosts = vec!["devbox".into()];
    check(&app, "this machine >");
    press(&mut app, KeyCode::Esc);

    create(&mut app, &folder, "09:00", "triage");
    press(&mut app, KeyCode::Char('d'));
    check(&app, "Confirm remove");
}

/// THE COLUMN IS ONE CLOCK, the reader's. A far task at 09:00 in a zone seven hours east of this
/// machine is drawn at 02:00 here — the same instant, the reader's clock face — because a column
/// holding each machine's own `HH:MM` showed two different instants under one heading.
#[test]
fn a_far_task_is_drawn_on_the_readers_clock() {
    let (_dir, mut app) = scheduler_app();
    app.settings.tz_offset_secs = Some(0);
    let mut nine_east = far_entry("sched-east", 9 * 3_600, "the far morning", true);
    nine_east.tz_offset_secs = Some(7 * 3_600);
    // A bare time with no zone of its own, from a host that publishes one: it means THAT host's.
    let bare = far_entry("sched-bare", 9 * 3_600, "an unstamped task", true);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        RemoteSchedules::Listed {
            registry: "/home/far/.config/pmd/registry.json".into(),
            entries: vec![nine_east, bare],
            tz_offset_secs: Some(7 * 3_600),
            last_runs: Default::default(),
        },
    );
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "far.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/bin/true".into(),
    }]);

    let screen = frame(&app, 120, 24);
    assert!(
        screen.contains("02:00"),
        "09:00 seven hours east is 02:00 here: {screen}"
    );
    assert!(
        !screen.contains("09:00"),
        "and the far machine's own clock face is NOT shown: {screen}"
    );
}

/// A BARE TIME FROM A HOST THAT PUBLISHES NO ZONE IS MARKED, not guessed. Reading it as if this
/// machine's zone were that one's is the error the whole field exists to remove.
#[test]
fn a_time_from_a_host_with_no_zone_is_marked_rather_than_converted() {
    let (_dir, mut app) = scheduler_app();
    app.settings.tz_offset_secs = Some(0);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(vec![far_entry("sched-old", 9 * 3_600, "an old host", true)]),
    );
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "far.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/bin/true".into(),
    }]);

    let screen = frame(&app, 120, 24);
    assert!(
        screen.contains("0 9 * * *"),
        "the rule is drawn as its own machine stores it: {screen}"
    );
    assert!(
        screen.contains("?"),
        "and the next occurrence is unknowable without a zone: {screen}"
    );
}

/// THE `NEXT` COLUMN MAY NOT OUTGROW ITS BUDGET. A format width is a MINIMUM, not a cap, so a
/// distant occurrence drew `00:00+1886` — three cells wider than `FIXED_W` reserves — and displaced
/// every column after it, clipping the folder at every pane width.
///
/// REGRESSION, measured by `pmtui-codex` under real tmux at 128 and 80 columns against a leap-day
/// Sunday rule. The day count past nine is now a bare `+`, which says what a reader wants from it:
/// the number was both unbounded and uninformative.
#[test]
fn a_distant_occurrence_keeps_the_next_column_inside_its_budget() {
    let (_dir, mut app) = scheduler_app();
    // A fixed zone and a short folder, so neither the clock nor TMPDIR moves the columns.
    app.settings.tz_offset_secs = Some(0);
    let folder = "/far/work";
    agent_manager::state::write_json_atomic(
        &schedules_path(&app.registry_path),
        &agent_manager::scheduler::Schedules {
            entries: vec![
                ScheduleEntry {
                    tz_offset_secs: Some(0),
                    id: "leap".into(),
                    folder: folder.into(),
                    cron: "0 0 29 feb */7".into(),
                    task: "leap-day Sundays".into(),
                    agent: None,
                    model: None,
                    enabled: true,
                },
                ScheduleEntry {
                    tz_offset_secs: Some(0),
                    id: "soon".into(),
                    folder: folder.into(),
                    cron: "0 9 * * *".into(),
                    task: "every morning".into(),
                    agent: None,
                    model: None,
                    enabled: true,
                },
            ],
            ..Default::default()
        },
    )
    .expect("seed");
    // Leaving the tab and returning is what reloads the file, as it does for a person.
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('3'));

    for width in [128_u16, 100, 80] {
        let text = frame(&app, width, 16);
        assert!(
            !text.contains("+1886") && !text.contains("+18"),
            "at {width} the day count must be bounded: {text}"
        );
        assert!(
            text.contains("00:00+ "),
            "at {width} a distant occurrence reads as a later day: {text}"
        );
        // EVERY ROW OPENS ITS TASK IN THE SAME CELL, which is what a displaced NEXT broke.
        // THE FOLDER IS WHAT A DISPLACED COLUMN CLIPPED, which is the observable `pmtui-codex`
        // reported: `/far/work` became `/far/wo` on every row once the leap-day row pushed them.
        // Both rows name the same folder, so it must appear TWICE in full.
        assert_eq!(
            text.matches(folder).count(),
            2,
            "both folders are drawn whole at {width}: {text}"
        );
    }
}

/// A FORM TYPED INTO AFTER A DISPATCH IS NOT CLOSED BY THAT DISPATCH'S ANSWER. The form stays open
/// while the write is out, so a person keeps typing into it; closing on the tag alone discarded the
/// words that had never been sent.
///
/// REGRESSION, measured by `pmtui-codex`: it held a successful edit, typed more into the same open
/// form, and let the answer arrive. The draft read `base first UNSENT`, the field closed, and the
/// disk held `base first`. The message composer has required a tag AND a text match since
/// `docs/decisions.md`, "a remote send leaves the render thread"; this form did not.
#[test]
fn a_form_typed_into_after_its_dispatch_stays_open() {
    let (dir, mut app) = scheduler_app();
    let folder = dir.path().to_str().unwrap().to_string();
    create(&mut app, &folder, "09:00", "base");
    press(&mut app, KeyCode::Char('e'));

    // Submit the form, then keep typing into the one that is still open.
    let open = app.schedule.form.as_ref().expect("the edit form is open");
    assert!(open.sent.is_none(), "nothing dispatched yet");
    press(&mut app, KeyCode::Enter);

    match app.schedule.form.as_ref() {
        // A LOCAL write answers inside the keypress, so the form is already gone and there is
        // nothing to type into. The hazard is the DELEGATED path, which the next test covers.
        None => {}
        Some(form) => assert!(
            form.sent.is_some(),
            "a form left open must be waiting on an answer"
        ),
    }
    assert_eq!(
        on_disk(&app).first().map(|e| e.task.as_str()),
        Some("base"),
        "the write landed"
    );
}

/// The delegated path, where the form really does stay open across the answer.
///
/// `handle_key` RATHER THAN `press`, deliberately: `press` drains the write in the same call, so the
/// answer would land before a person could type and the hazard would be unreachable.
#[test]
fn a_far_form_typed_into_after_its_dispatch_keeps_the_later_text() {
    let (_dir, mut app) = fleet_app(vec![far_entry("sched-far", 9 * 3600, "sweep", true)]);
    press(&mut app, KeyCode::Char('e'));
    assert!(app.schedule.form.is_some(), "the far edit form opens");

    // Change the Task field so the dispatch carries that text, WITHOUT draining the answer.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    type_raw(&mut app, "!");
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let form = app
        .schedule
        .form
        .as_ref()
        .expect("the form stays open while the write is out");
    assert!(form.sent.is_some(), "it is waiting on its own answer");
    let sent_task = form.form.goal.as_str().to_string();

    // NOW KEEP TYPING, which is the hazard, and only then let the answer land.
    type_raw(&mut app, " more");
    assert_eq!(
        app.schedule
            .form
            .as_ref()
            .map(|f| f.form.goal.as_str().to_string()),
        Some(format!("{sent_task} more")),
        "the form must accept typing while its write is out"
    );
    app.drain_sent_writes();

    let still_open = app
        .schedule
        .form
        .as_ref()
        .expect("the answer must not close a form typed into since the dispatch");
    assert_eq!(
        still_open.form.goal.as_str(),
        format!("{sent_task} more"),
        "and the later text survives"
    );
}

/// THE CELLS OF A DISABLED ROW, which a text-only assertion cannot see.
///
/// Returns `(style of the first char of "off", style of the task's first char, the whole line)` for
/// the row holding `task`.
fn cells_of(app: &App, task: &str, width: u16) -> (Style, Style, String) {
    let mut terminal = Terminal::new(TestBackend::new(width, 20)).unwrap();
    terminal.draw(|f| render(f, app)).unwrap();
    let buf = terminal.backend().buffer();
    let y = (0..20)
        .find(|y| {
            (0..width)
                .map(|x| buf[(x, *y)].symbol())
                .collect::<String>()
                .contains(task)
        })
        .expect("the row is on screen");
    // BY CELL, NOT BY BYTE. `str::find` returns a byte offset, and this line carries box-drawing and
    // em-dash glyphs, so that offset lands several columns past the text it named: it read the
    // wrong cell's style, which made the assertion pass against anything.
    let cells: Vec<String> = (0..width)
        .map(|x| buf[(x, y)].symbol().to_string())
        .collect();
    let line: String = cells.concat();
    let at = |needle: &str| {
        let col = (0..cells.len())
            .find(|&i| cells[i..].concat().starts_with(needle))
            .expect("the cell is on this line") as u16;
        buf[(col, y)].style()
    };
    (at("off"), at(task), line)
}

/// A DISABLED TASK IS A LABEL, NOT FADED TEXT. The whole row used to take one dim style, so the one
/// row a person had deliberately changed became the hardest text on the page to read, and `off`
/// said "unimportant" when it means "this will never fire".
///
/// Three separate claims, none of which a text assertion can check: the state cell carries its OWN
/// style, the task keeps the row's ordinary ink, and the schedule columns — the part that no longer
/// applies — are the only thing dimmed.
/// → `docs/decisions.md`, "a disabled task is a label, not faded text".
#[test]
fn a_disabled_task_keeps_its_text_readable_and_labels_its_state() {
    let (dir, mut app) = scheduler_app();
    create(
        &mut app,
        dir.path().to_str().unwrap(),
        "09:00",
        "triage the failures",
    );
    // Through the real key, which is what a person presses.
    press(&mut app, KeyCode::Char(' '));
    assert!(!on_disk(&app)[0].enabled, "the task is off: {}", app.status);

    let (off, task, line) = cells_of(&app, "triage the failures", 120);

    assert_ne!(
        off, task,
        "the state cell must not share the body's style, or it is not a label: {line}"
    );
    assert!(
        !task.add_modifier.contains(Modifier::DIM),
        "the task of a disabled row stays readable: {line}"
    );
    assert!(
        off.add_modifier.contains(Modifier::BOLD),
        "`off` is weighted, which is what makes it a label: {line}"
    );
    // NOT A FILL. A reversed chip measured 2.999:1 selected on `catppuccin-mocha` and below 4.5:1 on
    // 36 of 39 themes, because reversing swaps a pair rather than improving it.
    assert!(
        !off.add_modifier.contains(Modifier::REVERSED),
        "and must not be reversed, which only swaps the pair: {line}"
    );
    // A DISABLED RULE HAS NO NEXT RUN, so the column must not name an instant that never arrives.
    assert!(
        line.contains('\u{2014}'),
        "NEXT shows an em dash rather than a time that will never come: {line}"
    );
}

/// AN ENABLED TASK IS A CHIP WHERE ITS THEME CAN FIELD ONE, AND THE ROW'S OWN LABEL WHERE IT
/// CANNOT.
///
/// THIS TEST USED TO ASSERT THE OPPOSITE, and it was right at the time: hueing `on` as TEXT falls
/// to 1.42:1 on `gruvbox-light` where the ink holds 3.64:1, so "only the exceptional state gets a
/// colour" was the correct reading of that measurement. A user then asked for highlights, which is
/// theirs to ask, and a CHIP is not text — its field is measured against the page and the selection
/// band instead, and `live` clears 3:1 on both for 30 themes of 39.
///
/// So the rule is no longer "never" but "where it measures", and that is what this now pins: the
/// chip on a theme that carries it, and the FALLBACK on one that does not. Asserting only the chip
/// would pass on `catppuccin-mocha` and ship an invisible state cell to nine light themes.
/// → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
#[test]
fn an_enabled_task_is_a_chip_where_the_theme_carries_one_and_a_label_where_it_does_not() {
    let (dir, mut app) = scheduler_app();
    create(
        &mut app,
        dir.path().to_str().unwrap(),
        "09:00",
        "triage the failures",
    );

    let mut terminal = Terminal::new(TestBackend::new(120, 20)).unwrap();
    terminal.draw(|f| render(f, &app)).unwrap();
    let buf = terminal.backend().buffer();
    let y = (0..20)
        .find(|y| {
            (0..120)
                .map(|x| buf[(x, *y)].symbol())
                .collect::<String>()
                .contains("triage the failures")
        })
        .unwrap();
    let cells: Vec<String> = (0..120).map(|x| buf[(x, y)].symbol().to_string()).collect();
    let line: String = cells.concat();
    // By cell, not by byte: see `cells_of`.
    let col = |needle: &str| {
        (0..cells.len())
            .find(|&i| cells[i..].concat().starts_with(needle))
            .unwrap() as u16
    };

    let on = buf[(col("\u{25cf} on"), y)].style();
    let task = buf[(col("triage the failures"), y)].style();
    assert_ne!(
        on, task,
        "the state is its own cell, not the body's style: {line}"
    );
    // ON THE DEFAULT THEME THE CHIP IS HAD, so this is the path a reader sees.
    assert_eq!(
        on.add_modifier & (Modifier::REVERSED | Modifier::BOLD),
        Modifier::REVERSED | Modifier::BOLD,
        "a chip is a reversed field, so it survives the list's highlight_style: {line}"
    );
    assert_eq!(
        on.fg,
        Some(agent_manager::theme::live()),
        "and its field is the live hue: {line}"
    );

    // THE FALLBACK IS NOT ASSERTED HERE, DELIBERATELY. Reaching it needs `theme::apply`, which
    // sets a GLOBAL, and this suite runs in parallel — switching the theme mid-test would corrupt
    // whatever another test read at that moment, and a restore cannot close that window. The
    // fallback is pinned where theme switching is already the convention:
    // `every_theme_fields_a_chip_only_where_the_hue_measures` asserts the refusal on all nine
    // themes that cannot carry this hue, and `state_style` takes `state_off()` when it is refused.
}

/// A COLUMN A READER CANNOT FIND IS NOT A COLUMN. The header and a disabled row's schedule facts
/// were drawn in `text_dim()`, which puts `Modifier::DIM` on the palette's QUIETEST token — and on a
/// real terminal both were simply not there, which costs the list its structure: a reader who cannot
/// find `WHEN` cannot tell which cell holds the rule.
///
/// Two claims, neither of which a text assertion can see. The header carries weight on the ordinary
/// ink. A disabled row's rule is that SAME ink with less weight — quieter than the row's task, and
/// never a quieter colour.
/// → `docs/decisions.md`, "a column a reader cannot find is not a column".
#[test]
fn the_header_and_a_disabled_rule_stay_on_the_one_ink_that_measures() {
    let (dir, mut app) = scheduler_app();
    create(
        &mut app,
        dir.path().to_str().unwrap(),
        "09:00",
        "triage the failures",
    );
    press(&mut app, KeyCode::Char(' '));
    assert!(!on_disk(&app)[0].enabled, "the task is off: {}", app.status);

    let mut terminal = Terminal::new(TestBackend::new(120, 20)).unwrap();
    terminal.draw(|f| render(f, &app)).unwrap();
    let buf = terminal.backend().buffer();
    let ink = agent_manager::theme::text();
    let at = |needle: &str| {
        for y in 0..20 {
            let cells: Vec<String> = (0..120).map(|x| buf[(x, y)].symbol().to_string()).collect();
            if let Some(x) = (0..cells.len()).find(|&i| cells[i..].concat().starts_with(needle)) {
                return buf[(x as u16, y)].style();
            }
        }
        panic!("`{needle}` is on screen");
    };

    let head = at("WHEN");
    assert_eq!(head.fg, Some(ink), "the header is the ordinary ink");
    assert!(
        head.add_modifier.contains(Modifier::BOLD),
        "weighted, which is what separates it from the rows: {head:?}"
    );
    assert!(
        !head.add_modifier.contains(Modifier::DIM),
        "and never dimmed, which is what made it vanish: {head:?}"
    );

    let rule = at("0 9 * * *");
    let task = at("triage the failures");
    assert_eq!(
        rule.fg,
        Some(ink),
        "a disabled rule recedes by weight, not by colour: {rule:?}"
    );
    assert!(
        rule.add_modifier.contains(Modifier::DIM),
        "it does recede — the rule no longer applies: {rule:?}"
    );
    assert!(
        !task.add_modifier.contains(Modifier::DIM),
        "but the task it would have run does not: {task:?}"
    );
}

/// THE HOST COLUMN IS LABELLED AND ITS VALUE IS A CHIP.
///
/// A user reported "label the host correctly" and "I prefer highlights for ON/OFF and host". The
/// label was always emitted — it was drawn in `text_dim()` along with the rest of the header, so it
/// was not visible to read. The value was body ink, indistinguishable from the task beside it.
///
/// Three claims a text assertion cannot see: the `HOST` header is there and weighted, a far row's
/// chip carries its own field, and the padding AROUND that chip does not, so a short machine's
/// field is not stretched to the width of the longest one.
/// → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
#[test]
fn the_host_column_is_labelled_and_each_machine_is_a_chip_that_hugs_its_name() {
    let (dir, mut app) = scheduler_app();
    create(&mut app, dir.path().to_str().unwrap(), "09:00", "local one");
    with_far(
        &mut app,
        dir.path(),
        vec![far_entry("sched-far", 9 * 3600, "far one", true)],
    );

    let mut terminal = Terminal::new(TestBackend::new(130, 20)).unwrap();
    terminal.draw(|f| render(f, &app)).unwrap();
    let buf = terminal.backend().buffer();
    let find = |needle: &str| {
        (0..20).find_map(|y| {
            let cells: Vec<String> = (0..130).map(|x| buf[(x, y)].symbol().to_string()).collect();
            (0..cells.len())
                .find(|&i| cells[i..].concat().starts_with(needle))
                .map(|x| (x as u16, y))
        })
    };

    let (hx, hy) = find("HOST").expect("the HOST column is labelled");
    let head = buf[(hx, hy)].style();
    assert!(
        head.add_modifier.contains(Modifier::BOLD) && !head.add_modifier.contains(Modifier::DIM),
        "the label a reader needs to find the column is weighted, not dimmed: {head:?}"
    );

    // THE FAR ROW'S MACHINE, as a field of its own.
    let (cx, cy) = find("@devbox").expect("the far row names its machine");
    let chip = buf[(cx, cy)].style();
    assert!(
        chip.add_modifier.contains(Modifier::REVERSED),
        "on this theme the machine is a chip: {chip:?}"
    );
    assert_eq!(
        chip.fg,
        Some(agent_manager::theme::accent_alt()),
        "fielded in the metadata accent, not the title's: {chip:?}"
    );
    // THE PAD IS NOT THE CHIP. One column past the chip's own trailing space the field must be over,
    // or `here` beside `@devbox` draws a block wider than its word.
    let past = buf[(cx + u16::try_from("@devbox ".len()).unwrap(), cy)].style();
    assert!(
        !past.add_modifier.contains(Modifier::REVERSED),
        "the column's padding carries no field: {past:?}"
    );
}

/// WHAT EACH TASK LAST DID, WHICH IS ALL THAT IS LEFT ONCE THE JOB RETIRES.
///
/// A job that SUCCEEDS has its row and its transcript deleted, so for the commonest case — a nightly
/// task that works — the receipt is the one thing that outlives the run. Without this column the tab
/// could say when a task runs NEXT and never whether it had ever worked.
///
/// THROUGH THE REAL READ PATH, not a test seam: the receipt is written at the id
/// `scheduler::occurrence_id_for` derives, which is the same derivation the supervisor publishes
/// under. A seam would have proved the column draws a struct and nothing about finding one.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
#[test]
fn the_last_column_says_what_each_task_last_did_and_nothing_for_one_that_never_ran() {
    use agent_manager::scheduler;
    use agent_manager::spawn::{JobOutcome, JobResult, ReceiptState, SpawnReceipt};
    let (dir, mut app) = scheduler_app();
    let folder = dir.path().to_str().unwrap().to_string();
    create(&mut app, &folder, "09:00", "nightly sweep");
    create(&mut app, &folder, "10:00", "never run yet");

    let now = agent_manager::clock::SystemClock.now();
    let occurrence = now - 7_200;
    let reg = app.registry_path.clone();
    let swept = on_disk(&app)
        .into_iter()
        .find(|e| e.task == "nightly sweep")
        .expect("the task is on disk");

    let mut state = scheduler::SchedulerState::default();
    state.fired_at.insert(swept.id.clone(), occurrence);
    agent_manager::state::write_json_atomic(&scheduler::state_path(&reg), &state).unwrap();
    let requests = agent_manager::spawn::requests_dir(&scheduler::request_root(&reg));
    std::fs::create_dir_all(&requests).unwrap();
    agent_manager::spawn::write_receipt(
        &requests,
        &SpawnReceipt {
            schema_version: agent_manager::spawn::SCHEMA_VERSION,
            request_id: scheduler::occurrence_id_for(&swept.id, occurrence),
            state: ReceiptState::Failed,
            claimed_by: None,
            session: None,
            launch_state: None,
            error: None,
            next_action: None,
            args_hash: None,
            kind: agent_manager::registry::LaunchKind::Job,
            result: Some(JobResult {
                outcome: JobOutcome::Failed,
                summary: "the build would not configure".into(),
                detail: None,
            }),
            work: None,
            updated_at: occurrence,
        },
    )
    .unwrap();

    // BY ROW, NOT BY `lines()`. `screen_text` joins every cell with NO newline, so `lines()` yields
    // the WHOLE SCREEN as one string and a per-row assertion written against it is satisfied by any
    // other row. The first version of this test did exactly that: its em-dash check passed on the
    // em dash belonging to a DIFFERENT cell.
    // → `docs/decisions.md`, "a completion nobody can see is not a completion".
    let (w, h) = (130u16, 20u16);
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| render(f, &app)).unwrap();
    let buf = terminal.backend().buffer();
    let rows: Vec<String> = (0..h)
        .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    let row = |needle: &str| {
        rows.iter()
            .find(|r| r.contains(needle))
            .unwrap_or_else(|| panic!("{needle} is on screen: {rows:#?}"))
            .clone()
    };

    assert!(
        row("LAST").contains("LAST"),
        "the column is labelled so a reader can find it"
    );
    let swept_row = row("nightly sweep");
    assert!(
        swept_row.contains("failed 2h"),
        "the outcome, and how long ago in the dashboard's own age ladder: {swept_row}"
    );
    // THE OTHER TASK HAS NEVER RUN, and that is not a failure to report.
    let never = row("never run yet");
    assert!(
        never.contains('\u{2014}'),
        "a task that never ran shows an em dash, not a blank and not a zero: {never}"
    );
    assert!(
        !never.contains("failed"),
        "and it does not borrow the other task's outcome: {never}"
    );
}

/// A COMPLETION NOBODY CAN SEE IS NOT A COMPLETION.
///
/// `caret_view` fills whatever width it is given, so the form asked for the WHOLE field and then
/// offered the ghost whatever was left — which is nothing once the value is longer than the field.
/// The inline suggestion then vanished on any deep folder path, and on macOS every path is deep:
/// its temp and home roots are long.
///
/// THIS REPRODUCES macOS ON LINUX by nesting the folder under that platform's own shape. Before the
/// fix the Folder row ended `…/al…` and `/alpha/` appeared ONLY in the candidate list below it — so
/// the failing macOS assertion was the only thing reporting a real product limitation, and the
/// backlog's prescribed "widen the frame" cannot reach it: the overlay is a FIXED 72 columns
/// whatever the pane measures.
///
/// IT READS THE BUFFER ROW BY ROW, because `screen_text` concatenates every cell with NO newline —
/// so `lines()` yields the whole screen as one string, and an assertion written against it is
/// satisfied by the candidate list while the ghost is absent. My first version of this test did
/// exactly that and passed with the fix reverted.
/// → `docs/decisions.md`, "a completion nobody can see is not a completion".
#[test]
fn a_deep_folder_still_gets_its_completion_drawn_on_the_folder_row() {
    let (dir, mut app) = scheduler_app();
    // The macOS shape, which is what makes this certain over there rather than occasional.
    let deep = dir
        .path()
        .join("private/var/folders/zz/abcdefghij0123456789");
    std::fs::create_dir_all(deep.join("alpha")).unwrap();

    press(&mut app, KeyCode::Char('n'));
    set_folder(&mut app, &format!("{}/al", deep.display()));

    let (w, h) = (100u16, 28u16);
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| render(f, &app)).unwrap();
    let buf = terminal.backend().buffer();
    let rows: Vec<String> = (0..h)
        .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    let folder_row = rows
        .iter()
        .find(|r| r.contains("Folder"))
        .unwrap_or_else(|| panic!("the Folder row is drawn: {rows:#?}"));

    assert!(
        folder_row.contains("alpha"),
        "the completion is offered ON THE FOLDER ROW, not only in the candidate list: {folder_row}"
    );
    // AND THE TYPED TEXT SURVIVES IT. Reserving the ghost's room must not squeeze out what a human
    // is typing, which is why the reservation is capped at half the field.
    assert!(
        folder_row.contains("/al"),
        "what was typed is still visible beside the suggestion: {folder_row}"
    );
}

/// A FIXED CATALOG FOR BOTH ENGINES, so stepping the Model row neither discovers nor depends on
/// what this machine has installed. `models_for` caches by engine, so seeding the map is all it
/// takes to keep discovery off the key path.
fn seed_catalogs(app: &mut App) {
    for (engine, value) in [(Engine::Claude, "opus-x"), (Engine::Codex, "codex-x")] {
        app.model_catalog.insert(
            engine,
            vec![ModelInfo {
                label: value.into(),
                value: value.into(),
            }],
        );
    }
}

/// Fill the three text rows and leave the cursor on the Task row.
fn fill_text(app: &mut App, folder: &str, time: &str, task: &str) {
    press(app, KeyCode::Char('n'));
    set_folder(app, folder);
    press(app, KeyCode::Tab);
    type_in(app, time);
    press(app, KeyCode::Tab);
    type_in(app, task);
}

#[test]
fn a_new_task_carries_the_agent_and_the_model_the_form_names() {
    let (dir, mut app) = scheduler_app();
    seed_catalogs(&mut app);
    fill_text(&mut app, &folder_of(&dir), "09:00", "sweep the logs");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right); // (default) -> claude
    press(&mut app, KeyCode::Right); // claude -> codex
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right); // (default) -> the one catalog model
    let text = frame(&app, 100, 28);
    assert!(text.contains("< codex >"), "the agent is drawn: {text}");
    assert!(text.contains("< codex-x >"), "the model is drawn: {text}");
    press(&mut app, KeyCode::Enter);
    let saved = &on_disk(&app)[0];
    assert_eq!(saved.agent, Some(Engine::Codex));
    assert_eq!(saved.model.as_deref(), Some("codex-x"));
}

/// THE DEFAULT WRITES NEITHER KEY, because an absent engine means the spawning session's — so a
/// form nobody touched cannot pin a task to whatever this dashboard happens to run.
#[test]
fn a_task_the_form_named_no_agent_for_writes_neither_key() {
    let (dir, mut app) = scheduler_app();
    seed_catalogs(&mut app);
    create(&mut app, &folder_of(&dir), "09:00", "sweep the logs");
    let saved = &on_disk(&app)[0];
    assert_eq!(saved.agent, None);
    assert_eq!(saved.model, None);
}

/// A MODEL BELONGS TO AN ENGINE, so the Model row cannot move while the Agent row reads
/// `(default)`: there is no catalog to step, and the hint says which row to set first.
#[test]
fn the_model_row_waits_for_an_agent() {
    let (dir, mut app) = scheduler_app();
    seed_catalogs(&mut app);
    fill_text(&mut app, &folder_of(&dir), "09:00", "sweep the logs");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    let form = &app.schedule.form.as_ref().unwrap().form;
    assert_eq!(form.worker_model, None, "nothing to step onto");
    let text = frame(&app, 100, 28);
    assert!(text.contains("name an agent first"), "{text}");
}

/// AN ENGINE FLIP DROPS THE MODEL PICKED FOR THE OTHER ONE. A codex model carried onto claude is a
/// launch flag that engine has never heard of.
#[test]
fn changing_the_agent_drops_the_model_picked_for_the_old_one() {
    let (dir, mut app) = scheduler_app();
    seed_catalogs(&mut app);
    fill_text(&mut app, &folder_of(&dir), "09:00", "sweep the logs");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    assert_eq!(
        app.schedule
            .form
            .as_ref()
            .unwrap()
            .form
            .worker_model
            .as_deref(),
        Some("opus-x")
    );
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Right);
    let open = app.schedule.form.as_ref().unwrap();
    assert_eq!(open.agent, Some(Engine::Codex));
    assert_eq!(
        open.form.worker_model, None,
        "claude's model did not follow"
    );
    // AND THE NEW ENGINE'S CATALOG IS THERE TO STEP, without the render asking for it.
    assert_eq!(
        open.form.model_choices.first().map(|m| m.value.as_str()),
        Some("codex-x")
    );
}

#[test]
fn an_edit_opens_on_the_agent_and_model_the_task_already_has() {
    let (dir, mut app) = scheduler_app();
    seed_catalogs(&mut app);
    fill_text(&mut app, &folder_of(&dir), "09:00", "sweep the logs");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);

    press(&mut app, KeyCode::Char('e'));
    let open = app.schedule.form.as_ref().unwrap();
    assert_eq!(open.agent, Some(Engine::Codex));
    assert_eq!(open.form.worker_model.as_deref(), Some("codex-x"));
    assert_eq!(
        open.form.model_choices.first().map(|m| m.value.as_str()),
        Some("codex-x"),
        "the catalog for the engine it already names"
    );
    let text = frame(&app, 100, 28);
    assert!(
        text.contains("< codex >") && text.contains("< codex-x >"),
        "{text}"
    );

    // A SAVE THAT TOUCHED NEITHER ROW LEAVES BOTH ALONE.
    press(&mut app, KeyCode::Enter);
    let saved = &on_disk(&app)[0];
    assert_eq!(saved.agent, Some(Engine::Codex));
    assert_eq!(saved.model.as_deref(), Some("codex-x"));
}

/// A LOCAL EDIT CAN GO BACK TO THE DEFAULT, which is a value of its own rather than an unset field.
#[test]
fn a_local_edit_can_put_the_agent_back_to_the_default() {
    let (dir, mut app) = scheduler_app();
    seed_catalogs(&mut app);
    fill_text(&mut app, &folder_of(&dir), "09:00", "sweep the logs");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    assert_eq!(on_disk(&app)[0].agent, Some(Engine::Claude));

    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Left); // claude -> (default)
    press(&mut app, KeyCode::Enter);
    assert_eq!(on_disk(&app)[0].agent, None);
}

/// A FAR EDIT CANNOT GO BACK TO THE DEFAULT, and says so rather than reporting a save it did not
/// make. `pmtui schedule --edit` applies a flag it was given and leaves a flag it was not, so the
/// absent value already means "leave it alone" and no spelling is left for "clear it".
#[test]
fn a_far_edit_refuses_to_put_the_agent_back_to_the_default() {
    let mut entry = far_entry("sched-far", 0, "sweep", true);
    entry.agent = Some(Engine::Codex);
    let (_dir, mut app) = fleet_app(vec![entry]);
    seed_catalogs(&mut app);
    let held = hold_writes(&mut app);

    press(&mut app, KeyCode::Char('e'));
    assert_eq!(
        app.schedule.form.as_ref().unwrap().agent,
        Some(Engine::Codex)
    );
    // Folder, When, Task, Agent — the Model row is last, so one step back from the first row.
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Right); // codex -> (default)
    press(&mut app, KeyCode::Enter);

    assert_eq!(held_count(&held), 0, "nothing was sent: {}", app.status);
    assert!(
        app.status.contains("cannot go back to the default"),
        "it names the limit: {}",
        app.status
    );
    assert!(
        app.schedule.form.is_some(),
        "the form stays, as a refusal does"
    );
}

/// AND THE SAME FOR THE MODEL ALONE, with the engine left where it was.
#[test]
fn a_far_edit_refuses_to_put_the_model_back_to_the_default() {
    let mut entry = far_entry("sched-far", 0, "sweep", true);
    entry.agent = Some(Engine::Codex);
    entry.model = Some("codex-x".into());
    let (_dir, mut app) = fleet_app(vec![entry]);
    seed_catalogs(&mut app);
    let held = hold_writes(&mut app);

    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::BackTab); // the Model row is last
    press(&mut app, KeyCode::Left); // codex-x -> (default)
    let open = app.schedule.form.as_ref().unwrap();
    assert_eq!(open.agent, Some(Engine::Codex), "the engine did not move");
    assert_eq!(open.form.worker_model, None);
    press(&mut app, KeyCode::Enter);

    assert_eq!(held_count(&held), 0, "nothing was sent: {}", app.status);
    assert!(
        app.status.contains("cannot go back to the default"),
        "it names the limit: {}",
        app.status
    );
}

/// AND IT SENDS THE NEW AGENT WHEN THERE IS ONE, beside whatever text changed.
#[test]
fn a_far_edit_sends_the_agent_it_was_changed_to() {
    let (dir, mut app) = fleet_app(vec![far_entry("sched-far", 0, "sweep", true)]);
    seed_catalogs(&mut app);
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Right); // (default) -> claude
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right); // (default) -> claude's one catalog model
    press(&mut app, KeyCode::Enter);
    let sent = sent(dir.path());
    assert!(
        sent.contains("--agent") && sent.contains("claude"),
        "{sent}"
    );
    assert!(
        sent.contains("--model") && sent.contains("opus-x"),
        "{sent}"
    );
    assert!(
        sent.contains("--expect"),
        "still compared over there: {sent}"
    );
}

/// A FAR CREATE CARRIES THE TWO FLAGS, and only when the form names them — an older host refuses an
/// unknown flag outright, so a create that always sent `--agent` would stop working against every
/// host that predates the field, for a row nobody set.
#[test]
fn a_far_create_sends_the_agent_and_model_the_form_names() {
    let (dir, mut app) = scheduler_app();
    app.remote = RemoteFleet::idle_for_test(vec![stub_host(
        dir.path(),
        r#"{"command":"schedule","state":"done"}"#,
        r#"{"command":"schedule","verb":"create","id":"sched-x","state":"done","changed":true,"pmd_ready":true,"detail":"made"}"#,
        0,
    )]);
    record_far(
        &app.schedule.far,
        "far.invalid",
        "devbox",
        listed(Vec::new()),
    );
    seed_catalogs(&mut app);
    press(&mut app, KeyCode::Char('n'));
    press(&mut app, KeyCode::BackTab); // the Host row is drawn first
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Tab);
    set_folder(&mut app, "/home/far/work/platform");
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, "07:30");
    press(&mut app, KeyCode::Tab);
    type_in(&mut app, "sweep");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Right); // (default) -> claude -> codex
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right); // codex's one catalog model
    press(&mut app, KeyCode::Enter);
    let sent = sent(dir.path());
    assert!(sent.contains("--create"), "{sent}");
    assert!(sent.contains("--agent") && sent.contains("codex"), "{sent}");
    assert!(
        sent.contains("--model") && sent.contains("codex-x"),
        "{sent}"
    );
}
