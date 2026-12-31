//! The Settings view and the preferences file behind it: a table of settings, one dropdown per row,
//! what Enter does in each state, what it says when it cannot, and what the screen shows.
//!
//! Every test that commits keeps the dropdown on the value ALREADY IN FORCE. Applying is process-wide,
//! and this binary's other tests read a role colour at assert time, so switching the palette here would
//! make a screen drawn under one theme be compared against another's hue. The commit path is the same
//! code either way — the value is data — and the real switch is exercised on a real terminal in
//! `tests/integration/`.

use super::*;
use crate::settings::{SettingKind, Settings, load, save, settings_path};

/// The cursor a test is driving: the setting's, and the open dropdown's.
fn cursors(app: &App) -> (usize, Option<usize>) {
    match app.mode {
        UiMode::Settings { cursor, open } => (cursor, open),
        ref other => panic!("not in Settings: {other:?}"),
    }
}

/// The preferences belong to the dashboard that owns the registry, so a scratch `--registry` gets
/// scratch preferences. This is what keeps a test run out of the human's `pmtui.json`.
#[test]
fn the_preferences_land_beside_the_registry_they_belong_to() {
    assert_eq!(
        settings_path(std::path::Path::new("/home/dev/.config/pmd/registry.json")),
        std::path::PathBuf::from("/home/dev/.config/pmd/pmtui.json")
    );
    assert_eq!(
        settings_path(std::path::Path::new("/tmp/scratch/registry.json")),
        std::path::PathBuf::from("/tmp/scratch/pmtui.json")
    );
    // A bare filename has no directory part: the preferences join it wherever that is.
    assert_eq!(
        settings_path(std::path::Path::new("registry.json")),
        std::path::PathBuf::from("pmtui.json")
    );
}

/// An absent file is the DEFAULT, a present one round-trips, and a present-but-broken one is an error
/// rather than a silent default — the difference between "never set" and "your setting was ignored".
#[test]
fn preferences_default_when_absent_round_trip_when_written_and_report_when_broken() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pmtui.json");
    assert_eq!(
        load(&path).expect("an absent file is not an error"),
        Settings::default()
    );
    assert_eq!(
        Settings::default().theme,
        agent_manager::theme::DEFAULT_THEME
    );

    let mine = Settings {
        tz_offset_secs: None,
        theme: "tokyo-night".into(),
        hosts: Vec::new(),
    };
    save(&path, &mine).expect("write");
    assert_eq!(load(&path).expect("read back"), mine);
    // Stored as the ID, which is what `theme::apply` takes — a display name would not round-trip.
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"theme\""), "{text}");
    assert!(text.contains("tokyo-night"), "{text}");

    std::fs::write(&path, "{ not json").unwrap();
    assert!(load(&path).is_err(), "a broken file must be reported");
}

/// A broken file being an `Err` is not the same as a human LEARNING it is broken. Measured before
/// this test existed: pmtui started clean on a truncated `pmtui.json`, with nothing on screen and
/// nothing in Settings, so every setting the file held was silently lost. The error cannot be left
/// to `main`'s theme report — an unparseable file yields no theme id to refuse, so the default
/// theme applies cleanly and the failure reaches nobody.
#[test]
fn a_broken_preferences_file_reaches_the_human_as_a_status() {
    let dir = tempfile::tempdir().unwrap();
    let reg_path = dir.path().join("registry.json");
    std::fs::write(&reg_path, r#"{"projects":[]}"#).unwrap();
    std::fs::write(dir.path().join("pmtui.json"), "{ \"theme\": ").unwrap();

    let app = App::new(reg_path, "pm-test".into());
    assert!(
        !app.status.is_empty(),
        "a preferences file that will not parse must be named, not swallowed"
    );
    assert!(
        app.status.contains("pmtui.json"),
        "the status must name the file the human has to fix: {}",
        app.status
    );
    // A FAILURE IS NOT GREEN. The keybar colours by `status_is_failure`, so a status this
    // predicate misses is drawn in the colour of success — measured on a real pane before the
    // wording was fixed.
    assert!(
        crate::status_is_failure(&app.status),
        "a broken settings file must read as a failure, not a success: {}",
        app.status
    );
    // The default still stands: a broken file costs the settings, never the dashboard.
    assert_eq!(app.settings, Settings::default());
}

/// A file missing the field still parses: an older pmtui's preferences must not cost the human their
/// dashboard.
#[test]
fn a_preferences_file_from_another_pmtui_keeps_the_fields_it_has() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pmtui.json");
    std::fs::write(&path, "{}").unwrap();
    assert_eq!(
        load(&path).expect("an empty object is valid"),
        Settings::default()
    );
    std::fs::write(&path, r#"{"theme":"nord","something-newer":7}"#).unwrap();
    assert_eq!(
        load(&path).expect("an unknown field is ignored").theme,
        "nord"
    );
}

/// The row states the value in force, by NAME, and every setting gets one row — that is what makes the
/// page cost one line per setting however many there are.
#[test]
fn a_setting_row_names_its_value_and_offers_the_rest() {
    let app = app_with(Vec::new(), UiMode::Normal);
    let row = app.setting_row(SettingKind::Theme);
    let active = agent_manager::theme::active();
    let current = row.current.expect("the active theme is offered");
    assert_eq!(row.options[current].value, active);
    assert_eq!(
        row.value, row.options[current].label,
        "the value is the NAME"
    );
    assert_ne!(
        row.value, active,
        "…not the id, which is the file's business"
    );
    assert_eq!(row.options.len(), app.themes.len());
    // The note is the dark/light word, the one fact a theme's name does not always carry.
    for option in &row.options {
        assert!(
            matches!(option.note.as_str(), "dark" | "light"),
            "{option:?}"
        );
    }
    // The NAMES rather than the count: adding a setting should be a deliberate edit here, and a
    // bare number says nothing about which one arrived.
    let names: Vec<&str> = SettingKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        vec![
            "Theme",
            "Updates",
            "Host updates",
            "Remote hosts",
            "Time zone"
        ]
    );
    // An ACTING row offers nothing to pick: both update rows do the one thing their state leaves,
    // so a dropdown over either would be a list of one. `Host updates` is the fleet twin of
    // `Updates` and must keep that shape rather than growing a list of hosts to choose between.
    for kind in [
        SettingKind::Updates,
        SettingKind::RemoteUpdates,
        SettingKind::Hosts,
    ] {
        assert_eq!(kind.gesture(), crate::settings::Gesture::Act, "{kind:?}");
    }
    for kind in SettingKind::ALL {
        assert!(!kind.summary().is_empty(), "{kind:?} needs a summary");
    }
}

/// A stored value this build does not offer is SAID to be unknown, rather than shown as a choice.
#[test]
fn an_unknown_stored_value_says_it_is_unknown() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.themes.clear();
    let row = app.setting_row(SettingKind::Theme);
    assert_eq!(row.current, None);
    assert!(row.value.contains("(unknown)"), "{}", row.value);
}

/// `0` is a VIEW KEY: it reaches Settings from either working view, and from Settings the other two
/// numbers go straight to their view rather than stacking up an overlay to unwind.
#[test]
fn the_numbered_views_reach_settings_and_each_other() {
    let mut app = app_with(vec![view("a", Posture::Working, vec![])], UiMode::Normal);
    handle_key(&mut app, KeyCode::Char('0'), KeyModifiers::NONE);
    assert_eq!(cursors(&app), (0, None));
    // Already here: `0` is inert rather than a reset.
    handle_key(&mut app, KeyCode::Char('0'), KeyModifiers::NONE);
    assert_eq!(cursors(&app), (0, None));

    handle_key(&mut app, KeyCode::Char('2'), KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Board));
    handle_key(&mut app, KeyCode::Char('0'), KeyModifiers::NONE);
    assert_eq!(cursors(&app), (0, None));
    handle_key(&mut app, KeyCode::Char('1'), KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Normal));
}

/// ENTER OPENS, ENTER PICKS. Two presses to change a value, and the dropdown opens ON the value in
/// force so it answers "what is set?" before it offers to change it.
#[test]
fn enter_opens_the_dropdown_then_commits_the_row_under_it() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    let row = app.setting_row(SettingKind::Theme);
    let current = row.current.expect("a current theme");

    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(
        cursors(&app),
        (0, Some(current)),
        "the dropdown must open on the value in force"
    );
    // Opening changes nothing on its own.
    assert!(!app.settings_path.exists());

    let choice = row.options[current].clone();
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(cursors(&app), (0, None), "committing closes the dropdown");
    assert_eq!(agent_manager::theme::active(), choice.value);
    assert_eq!(app.settings.theme, choice.value);
    assert_eq!(
        app.status,
        format!("theme → {}", choice.label),
        "the status names the setting and the value's NAME"
    );
    assert_eq!(
        load(&app.settings_path)
            .expect("the choice was written")
            .theme,
        choice.value
    );
}

/// Esc closes the DROPDOWN, not the view: a mis-press costs a keystroke, not the place you were in. A
/// second Esc leaves, and neither applies anything.
#[test]
fn esc_closes_the_dropdown_first_and_the_view_second() {
    for key in [KeyCode::Esc, KeyCode::Char('q')] {
        let mut app = app_with(Vec::new(), UiMode::Normal);
        app.open_settings();
        let before = agent_manager::theme::active();
        handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        app.settings_move(3);
        assert!(matches!(app.mode, UiMode::Settings { open: Some(_), .. }));

        handle_key(&mut app, key, KeyModifiers::NONE);
        assert_eq!(cursors(&app), (0, None), "{key:?} must close the list only");
        handle_key(&mut app, key, KeyModifiers::NONE);
        assert!(matches!(app.mode, UiMode::Normal), "{key:?}");
        assert!(
            !app.should_quit,
            "{key:?} in Settings is the way back, not a quit"
        );
        assert_eq!(agent_manager::theme::active(), before, "{key:?}");
        assert!(
            !app.settings_path.exists(),
            "{key:?} wrote preferences it was never asked to"
        );
    }
}

/// `2` switches views from a row and is SWALLOWED while a dropdown is down — the open list owns the
/// keyboard, like every other picker in this dashboard.
#[test]
fn an_open_dropdown_keeps_the_view_keys_to_itself() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let before = cursors(&app);
    for key in ['2', '0'] {
        handle_key(&mut app, KeyCode::Char(key), KeyModifiers::NONE);
        assert_eq!(cursors(&app), before, "`{key}` escaped the open dropdown");
    }
}

/// Movement is the same keys in both states, clamped to whichever list is live.
#[test]
fn the_same_keys_move_whichever_cursor_is_live() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    // The ROW cursor moves, then CLAMPS at the last setting rather than wrapping or running off.
    handle_key(&mut app, KeyCode::Char('j'), KeyModifiers::NONE);
    assert_eq!(cursors(&app), (1, None));
    let last_setting = SettingKind::ALL.len() - 1;
    // `j` moves ONE row; `End`/`PageDown` jump to the last. Asserted separately because lumping
    // them together only passed while there happened to be three settings, where one `j` from row
    // 1 already was the last — so adding a fourth broke a test that was really checking clamping.
    handle_key(&mut app, KeyCode::Char('j'), KeyModifiers::NONE);
    assert_eq!(cursors(&app), (2, None), "j moves one row");
    for key in [KeyCode::End, KeyCode::PageDown] {
        handle_key(&mut app, key, KeyModifiers::NONE);
        assert_eq!(cursors(&app), (last_setting, None), "{key:?}");
    }
    // And `j` at the last row CLAMPS rather than wrapping or running off.
    handle_key(&mut app, KeyCode::Char('j'), KeyModifiers::NONE);
    assert_eq!(cursors(&app), (last_setting, None), "j clamps at the end");
    // Back to Theme, whose dropdown the rest of this test drives.
    handle_key(&mut app, KeyCode::Home, KeyModifiers::NONE);
    assert_eq!(cursors(&app), (0, None));

    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let last = app.setting_row(SettingKind::Theme).options.len() - 1;
    app.settings_select(0);
    for (key, want) in [
        (KeyCode::Char('j'), 1),
        (KeyCode::Down, 2),
        (KeyCode::Char('k'), 1),
        (KeyCode::Up, 0),
        // Already at the top: clamped, not wrapped to the bottom.
        (KeyCode::Up, 0),
        (KeyCode::PageDown, app::scroll::PAGE_LINES),
        (KeyCode::PageUp, 0),
        (KeyCode::End, last),
        // …and at the bottom too.
        (KeyCode::Char('j'), last),
        (KeyCode::Home, 0),
    ] {
        handle_key(&mut app, key, KeyModifiers::NONE);
        assert_eq!(cursors(&app), (0, Some(want)), "{key:?}");
    }

    // Outside Settings every one of these is inert rather than a panic on the wrong mode.
    app.mode = UiMode::Normal;
    app.settings_move(1);
    app.settings_select(2);
    app.settings_open();
    app.settings_close();
    app.settings_commit();
    assert!(matches!(app.mode, UiMode::Normal));
}

/// A value that will not apply is REPORTED and not written: a preferences file naming one would fail the
/// same way at every start, with nothing on screen saying why.
#[test]
fn a_value_that_cannot_be_applied_is_reported_and_never_saved() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    let before = agent_manager::theme::active();
    // `available()` cannot produce this row — it only offers themes that load — so it is built by hand:
    // the branch exists for a picker that has somehow been handed one, and the alternative to covering
    // it is trusting that it never will be.
    app.themes = vec![agent_manager::theme::ThemeChoice {
        id: "no-such-theme".into(),
        display: "No Such Theme".into(),
        variant: "dark",
    }];
    app.mode = UiMode::Settings {
        cursor: 0,
        open: Some(0),
    };
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);

    assert!(
        app.status.contains("could not use theme no-such-theme"),
        "{}",
        app.status
    );
    assert_eq!(agent_manager::theme::active(), before);
    assert_eq!(app.settings.theme, before, "the setting was not changed");
    assert!(!app.settings_path.exists(), "a refused value was written");

    // An empty list cannot commit anything, and must not index out of bounds.
    app.themes.clear();
    app.status = "ready".into();
    app.mode = UiMode::Settings {
        cursor: 0,
        open: Some(0),
    };
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.status, "ready");
}

/// When the value applies but cannot be remembered, the status says BOTH — "it works now" and "it will
/// not survive a restart" are different facts and the human needs the second one.
#[test]
fn a_value_that_cannot_be_saved_says_it_is_on_for_now() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.settings_path = std::path::PathBuf::from("/nonexistent/pm-settings/pmtui.json");
    app.open_settings();
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let (_, open) = cursors(&app);
    let choice = app.setting_row(SettingKind::Theme).options[open.unwrap()].clone();
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);

    assert_eq!(agent_manager::theme::active(), choice.value, "it did apply");
    assert!(
        app.status.starts_with(&format!(
            "theme → {} for now; could not save it",
            choice.label
        )),
        "{}",
        app.status
    );
}

/// A stray lifecycle key must do NOTHING here, open dropdown or not. Settings is a list of preferences,
/// and `d` on a row of it cannot be allowed to reach the session under the dashboard's selection.
#[test]
fn no_session_key_is_routed_from_settings() {
    let mut app = app_with(
        vec![view("alpha", Posture::Working, vec![])],
        UiMode::Normal,
    );
    for open in [false, true] {
        app.open_settings();
        if open {
            handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        }
        let before = format!("{:?}|{}", app.mode, app.status);
        for key in [
            'd', 'p', 'r', 'n', 's', 'g', 'i', 'm', 'c', 'v', 'f', 'e', 'w', 'R', '?',
        ] {
            handle_key(&mut app, KeyCode::Char(key), KeyModifiers::NONE);
            assert_eq!(
                format!("{:?}|{}", app.mode, app.status),
                before,
                "`{key}` did something from Settings (dropdown open: {open})"
            );
        }
    }
}

/// THE SCREEN, closed: one row per setting with its value and what it governs, and the file named where
/// a title belongs.
#[test]
fn the_settings_screen_is_a_table_of_settings() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.settings_path = std::path::PathBuf::from("/home/dev/.config/pmd/pmtui.json");
    app.open_settings();
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);

    assert!(screen.contains("SETTINGS"), "{screen}");
    for want in [
        "Setting",
        "Value",
        "Theme",
        SettingKind::Theme.summary(),
        "What it does",
        // `▾` is the affordance: it says a list lives under this row.
        "▾",
        "/home/dev/.config/pmd/pmtui.json",
    ] {
        assert!(screen.contains(want), "no {want:?}: {screen}");
    }
    let row = app.setting_row(SettingKind::Theme);
    assert!(screen.contains(&row.value), "{screen}");
    // The CLOSED view is the table and nothing else: no option list is on screen until Enter.
    let other = row
        .options
        .iter()
        .find(|option| option.label != row.value)
        .expect("more than one theme");
    assert!(
        !screen.contains(&other.label),
        "an unopened dropdown is showing its options: {screen}"
    );

    // Same chrome as every other view — the tab strip (Settings active) and the keybar. The way BACK is
    // the `1 Sessions` tab, as it is on the Task view.
    let rows = screen_rows(&terminal);
    assert!(
        rows[0].0.contains("Settings"),
        "no tab strip: {}",
        rows[0].0
    );
    assert!(rows[0].0.contains("Sessions"), "no way back: {}", rows[0].0);
    let badge = styles_under_row(&terminal, "pmtui", " 0 ").expect("the Settings tab badge");
    assert!(
        badge[1].1.contains(Modifier::REVERSED),
        "the tab badge lost its shape: {badge:?}"
    );
    let keybar = &rows.last().expect("a keybar").0;
    for chip in ["Enter", "Change", "Move"] {
        assert!(
            keybar.contains(chip),
            "{chip} is not on the keybar: {keybar}"
        );
    }
}

/// THE SCREEN, open: the options under their own row, the value in force marked, and a keybar that says
/// what this state's keys do.
#[test]
fn the_open_dropdown_lists_its_values_under_the_row() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    let rows = screen_rows(&terminal);
    let row = app.setting_row(SettingKind::Theme);

    // The list is titled with the setting it belongs to and holds NAMES — no ids, no colour swatches.
    assert!(screen.contains("Theme"), "{screen}");
    for option in row.options.iter().take(3) {
        assert!(
            screen.contains(&option.label),
            "no {:?}: {screen}",
            option.label
        );
    }
    assert!(
        !screen.contains(&row.options[1].value),
        "the list is showing ids: {screen}"
    );

    // `●` marks the value IN FORCE, on exactly one option row.
    let marked: Vec<&String> = rows
        .iter()
        .map(|(text, _)| text)
        .filter(|text| text.contains('●') && row.options.iter().any(|o| text.contains(&o.label)))
        .collect();
    assert_eq!(marked.len(), 1, "{screen}");
    assert!(
        marked[0].contains(&row.value),
        "the mark is on the wrong row: {}",
        marked[0]
    );

    // It hangs UNDER its row, and never reaches the keybar.
    let table_row = rows
        .iter()
        .position(|(text, _)| text.contains("Theme") && text.contains('▾'))
        .expect("the settings row");
    let first_option = rows
        .iter()
        .position(|(text, _)| text.contains(&row.value) && text.contains('●'))
        .expect("the marked option");
    assert!(
        first_option > table_row,
        "the dropdown is not under its row: {screen}"
    );
    assert!(
        rows.last().is_some_and(|(text, _)| !text.contains('●')),
        "the dropdown reached the keybar: {screen}"
    );

    let keybar = &rows.last().expect("a keybar").0;
    for chip in ["Select", "Cancel", "Move"] {
        assert!(
            keybar.contains(chip),
            "{chip} is not on the keybar: {keybar}"
        );
    }
}

/// THE CURSOR IS DRAWN, not merely highlighted — and it moves.
///
/// The regression this pins: the cursor used to be a selection BACKGROUND only, and `bg.selection` is
/// the same colour as `bg.elevated` in Catppuccin Mocha, so inside the dropdown the cursor row looked
/// exactly like every other row. `j` worked and the screen did not say so — user: *"the high light on
/// the row item makes it looks like it doesn't work"*. So the assertion is about FOREGROUND and a drawn
/// caret, the two things a background cannot collide with.
#[test]
fn the_dropdown_cursor_is_visible_and_follows_the_keys() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();

    // Closed: the caret is on the settings row, because that is what the keys move.
    let rows = screen_rows(&terminal);
    let carets: Vec<&String> = rows
        .iter()
        .map(|(text, _)| text)
        .filter(|text| text.contains('▸'))
        .collect();
    assert_eq!(carets.len(), 1, "{}", screen_text(&terminal));
    assert!(carets[0].contains("Theme"), "{}", carets[0]);

    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let row = app.setting_row(SettingKind::Theme);
    let caret_row = |terminal: &Terminal<TestBackend>| {
        let rows = screen_rows(terminal);
        let found: Vec<String> = rows
            .iter()
            .map(|(text, _)| text.clone())
            .filter(|text| text.contains('▸'))
            .collect();
        assert_eq!(found.len(), 1, "one caret, not {}", found.len());
        found[0].clone()
    };

    // Open: the caret is in the LIST, on the value in force, and nowhere else — the settings row must
    // not keep a cursor while the list owns the keys.
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let on_open = caret_row(&terminal);
    assert!(on_open.contains(&row.value), "{on_open}");
    assert!(
        !on_open.contains('▾'),
        "the caret stayed on the settings row: {on_open}"
    );

    // …and it FOLLOWS the keys, one row per press.
    for step in 1..=3usize {
        handle_key(&mut app, KeyCode::Char('j'), KeyModifiers::NONE);
        terminal.draw(|frame| render(frame, &app)).unwrap();
        let wanted = &row.options[row.current.unwrap() + step].label;
        let line = caret_row(&terminal);
        assert!(
            line.contains(wanted),
            "after {step} presses the caret is not on {wanted:?}: {line}"
        );
    }

    // THE PROPERTY A BACKGROUND COULD NOT KEEP: the cursor row differs from its neighbours in
    // FOREGROUND, so it reads on a theme whose selection colour is its surface colour.
    let painted = screen_rows_styled(&terminal);
    let cursor_fg: Vec<Color> = painted
        .iter()
        .find(|(text, _)| text.contains('▸'))
        .map(|(_, cells)| cells.iter().map(|(fg, _)| *fg).collect())
        .expect("the cursor row");
    let plain = &row.options[0].label;
    let plain_fg: Vec<Color> = painted
        .iter()
        .find(|(text, _)| text.contains(plain) && !text.contains('▸'))
        .map(|(_, cells)| cells.iter().map(|(fg, _)| *fg).collect())
        .expect("a row that is not the cursor");
    assert_ne!(
        cursor_fg, plain_fg,
        "the cursor row is only distinguishable by background, which some themes do not show"
    );
}

/// A short terminal puts the list where the room is rather than off the bottom edge.
#[test]
fn the_dropdown_stays_on_screen_when_the_terminal_is_short() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let mut terminal = Terminal::new(TestBackend::new(80, MIN_H + 2)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    let row = app.setting_row(SettingKind::Theme);
    assert!(
        screen.contains(&row.value),
        "the list vanished instead of fitting: {screen}"
    );
    assert!(
        !app.settings_hits.borrow().is_empty(),
        "no clickable options: {screen}"
    );
}

/// THE POINTER DOES WHAT THE KEYS DO: a click on a row opens its list, a click on an option picks it,
/// and a wheel moves whichever cursor is live.
#[test]
fn clicks_open_a_row_and_pick_an_option() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();

    let click = |app: &mut App, row: u16| {
        let mut handled = false;
        handle_event(
            app,
            Event::Mouse(ratatui::crossterm::event::MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: 20,
                row,
                modifiers: KeyModifiers::NONE,
            }),
            &mut handled,
        );
        handled
    };
    let wheel = |app: &mut App, kind, row| {
        let mut handled = false;
        handle_event(
            app,
            Event::Mouse(ratatui::crossterm::event::MouseEvent {
                kind,
                column: 20,
                row,
                modifiers: KeyModifiers::NONE,
            }),
            &mut handled,
        );
        handled
    };

    // A click on the Theme row opens its dropdown, on the value in force.
    let (row_y, _) = app.settings_hits.borrow()[0];
    assert!(click(&mut app, row_y));
    let current = app.setting_row(SettingKind::Theme).current.unwrap();
    assert_eq!(cursors(&app), (0, Some(current)));
    assert!(!app.settings_path.exists(), "opening wrote preferences");

    // Now the OPTIONS own the hit list. A wheel over them moves the dropdown's cursor…
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let (option_y, _) = app.settings_hits.borrow()[1];
    assert!(wheel(&mut app, MouseEventKind::ScrollDown, option_y));
    assert_eq!(cursors(&app), (0, Some(current + 1)));
    assert!(wheel(&mut app, MouseEventKind::ScrollUp, option_y));
    assert_eq!(cursors(&app), (0, Some(current)));
    // …and a wheel over a row nothing was drawn on does nothing at all.
    let empty = app
        .settings_hits
        .borrow()
        .iter()
        .map(|(y, _)| *y)
        .max()
        .expect("drawn rows")
        + 1;
    assert!(!wheel(&mut app, MouseEventKind::ScrollDown, empty));
    assert_eq!(cursors(&app), (0, Some(current)));

    // A click on the option in force commits it — the same path Enter takes — and closes the list.
    let in_force = app
        .settings_hits
        .borrow()
        .iter()
        .find(|(_, index)| *index == current)
        .map(|(y, _)| *y)
        .expect("the current option is on screen");
    assert!(click(&mut app, in_force));
    assert_eq!(cursors(&app), (0, None), "a pick closes the list");
    assert!(app.status.starts_with("theme → "), "{}", app.status);
    assert!(app.settings_path.exists(), "a pick did not save");

    // A stale hit region is a lie: leaving the view clears them, so a click on the next frame's session
    // list cannot land on a setting.
    handle_key(&mut app, KeyCode::Char('1'), KeyModifiers::NONE);
    terminal.draw(|frame| render(frame, &app)).unwrap();
    assert!(app.settings_hits.borrow().is_empty());
}

/// Nothing here scrolls under the pointer, so no pane rect is published: a wheel over Settings must not
/// scroll a session list that is not on screen.
#[test]
fn settings_publishes_no_pane_rects() {
    let mut app = app_with(vec![view("a", Posture::Working, vec![])], UiMode::Normal);
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    assert_ne!(
        app.panes.get(),
        PaneRects::default(),
        "the list view publishes rects"
    );
    app.open_settings();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    assert_eq!(app.panes.get(), PaneRects::default());
}

/// A terminal below the floor says so, in Settings as anywhere else, rather than drawing a frame with
/// nothing in it.
#[test]
fn a_tiny_terminal_says_so_instead_of_drawing_settings() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.open_settings();
    let mut terminal = Terminal::new(TestBackend::new(MIN_W - 1, MIN_H - 1)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("too small"), "{screen}");
    assert!(!screen.contains("SETTINGS"), "{screen}");

    // …and the smallest terminal it DOES draw in still draws the table rather than a bare frame.
    let mut terminal = Terminal::new(TestBackend::new(MIN_W, MIN_H)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    assert!(screen_text(&terminal).contains("SETTINGS"));
}

/// THE SHAPE A HUMAN HAND-EDITS. `hosts` is the one setting with no UI, so this file IS its
/// interface: a typo here is the whole feature silently not existing, which is exactly what it
/// looked like the first time it was tried against a real host.
#[test]
fn hand_written_hosts_parse_with_their_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    let path = settings_path(&registry);
    std::fs::write(
        &path,
        r#"{"theme":"catppuccin-mocha",
            "hosts":[{"ssh":"devbox.example.com","label":"devbox"}]}"#,
    )
    .unwrap();
    let s = load(&path).expect("a hand-written hosts list parses");
    assert_eq!(s.hosts.len(), 1, "the host survived the load");
    assert_eq!(s.hosts[0].ssh, "devbox.example.com");
    assert_eq!(s.hosts[0].display(), "devbox");
    // The two fields a human will not write get stock values, not empty strings.
    assert_eq!(s.hosts[0].socket, agent_manager::remote::DEFAULT_SOCKET);
    assert_eq!(s.hosts[0].bin, agent_manager::remote::DEFAULT_BIN);
}

/// A settings file with NO hosts key is a local-only dashboard, not an error.
#[test]
fn no_hosts_key_is_a_local_only_dashboard() {
    let dir = tempfile::tempdir().unwrap();
    let path = settings_path(&dir.path().join("registry.json"));
    std::fs::write(&path, r#"{"theme":"catppuccin-mocha"}"#).unwrap();
    assert!(load(&path).expect("parses").hosts.is_empty());
}
/// THE TWO FLEET ROWS READ THE FLEET, so the value a human sees is the hosts actually polled.
/// `Hosts` names the single host it has, because "1 host" says nothing about which.
#[test]
fn the_fleet_rows_report_what_is_configured() {
    use agent_manager::remote::{RemoteFleet, RemoteHost};

    let mut app = app_with(Vec::new(), UiMode::Normal);
    assert_eq!(app.setting_row(SettingKind::Hosts).value, "none");
    assert_eq!(
        app.setting_row(SettingKind::RemoteUpdates).value,
        "no hosts configured"
    );

    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("one.invalid")]);
    assert_eq!(
        app.setting_row(SettingKind::Hosts).value,
        "1 · one.invalid",
        "a single host is NAMED"
    );
    assert_eq!(app.setting_row(SettingKind::RemoteUpdates).value, "1 host");

    app.remote = RemoteFleet::idle_for_test(vec![
        RemoteHost::new("one.invalid"),
        RemoteHost::new("two.invalid"),
    ]);
    assert_eq!(app.setting_row(SettingKind::Hosts).value, "2 hosts");
    assert_eq!(app.setting_row(SettingKind::RemoteUpdates).value, "2 hosts");

    // An ACTING row has no list, so neither grows a dropdown as hosts arrive.
    for kind in [SettingKind::Hosts, SettingKind::RemoteUpdates] {
        let row = app.setting_row(kind);
        assert!(row.options.is_empty(), "{kind:?}");
        assert_eq!(row.current, None, "{kind:?}");
    }
}

/// `Remote hosts` → Enter opens the LIST; `a` there opens the one-line field, and `Enter` saves.
/// The field is the composer's sibling, so the same editing keys work.
#[test]
fn the_hosts_row_adds_a_target_through_its_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.settings_path = dir.path().join("pmtui.json");
    app.mode = UiMode::Settings {
        cursor: SettingKind::ALL
            .iter()
            .position(|k| *k == SettingKind::Hosts)
            .unwrap(),
        open: None,
    };
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Hosts { .. }), "{:?}", app.mode);
    handle_key(&mut app, KeyCode::Char('a'), KeyModifiers::NONE);
    assert!(
        matches!(app.mode, UiMode::EditingHost { .. }),
        "{:?}",
        app.mode
    );

    for c in "box.invalid".chars() {
        handle_key(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
    }
    // One editing key, to prove the field is the shared one rather than a bespoke buffer.
    handle_key(&mut app, KeyCode::Backspace, KeyModifiers::NONE);
    handle_key(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.remote.hosts().len(), 1);
    assert_eq!(app.remote.hosts()[0].ssh, "box.invalid");

    // Esc drops the next one and lands back on the LIST, not the dashboard.
    app.begin_add_host();
    handle_key(&mut app, KeyCode::Char('x'), KeyModifiers::NONE);
    handle_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Hosts { .. }), "{:?}", app.mode);
    assert_eq!(app.remote.hosts().len(), 1, "nothing was added");

    // And Esc from the LIST goes back to Settings, where it was opened from.
    handle_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(
        matches!(app.mode, UiMode::Settings { .. }),
        "{:?}",
        app.mode
    );
}

/// THE LIST IS EDITABLE, which is the whole reason it exists: a write-only field left no way to
/// fix a typo or drop a host short of hand-editing `pmtui.json`.
#[test]
fn a_host_can_be_relabelled_retargeted_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.settings_path = dir.path().join("pmtui.json");
    app.begin_add_host();
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        input.insert_str("box.invalid");
    }
    app.submit_host_edit();
    assert!(matches!(app.mode, UiMode::Hosts { cursor: 0 }));

    // `r` SEEDS nothing (there is no label yet) and sets one; the section header shows it at once, so the
    // FLEET's copy has to change too — a frame reads the host out of the fleet.
    handle_key(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
    for c in "devbox".chars() {
        handle_key(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.remote.hosts()[0].display(), "devbox");
    assert_eq!(app.settings.hosts[0].label.as_deref(), Some("devbox"));

    // An EMPTY label clears it, and the host shows its target again.
    handle_key(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        assert_eq!(
            input.as_str(),
            "devbox",
            "seeded with the label it replaces"
        );
        for _ in 0..6 {
            input.backspace();
        }
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.remote.hosts()[0].display(), "box.invalid");

    // `e` SEEDS the target, so a typo is edited rather than retyped.
    handle_key(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        assert_eq!(input.as_str(), "box.invalid");
        for _ in 0..11 {
            input.backspace();
        }
        input.insert_str("other.invalid");
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.remote.hosts().len(), 1, "retarget is not an add");
    assert_eq!(app.remote.hosts()[0].ssh, "other.invalid");

    // `d` drops it, with no confirmation: nothing of the human's is destroyed.
    handle_key(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    assert!(app.remote.is_empty(), "its rows leave the list");
    assert!(app.settings.hosts.is_empty(), "and it is forgotten");
    assert!(app.status.contains("removed"), "{:?}", app.status);

    // The saved file agrees, so a restart does not bring it back.
    let saved = std::fs::read_to_string(&app.settings_path).unwrap();
    assert!(!saved.contains("other.invalid"), "{saved}");
}

/// Every key in the list says what it did when there is NO host to act on — the recurring bug in
/// this UI is a key that looks broken.
#[test]
fn the_empty_host_list_answers_every_key() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.begin_hosts();
    for (key, expect) in [
        (KeyCode::Char('e'), "ssh target"),
        (KeyCode::Char('r'), "labels a host"),
        (KeyCode::Char('d'), "removes a host"),
    ] {
        app.status = String::new();
        handle_key(&mut app, key, KeyModifiers::NONE);
        assert!(app.status.contains(expect), "{key:?}: {:?}", app.status);
    }
    // Moving on an empty list is inert rather than a panic or a wrapped cursor.
    handle_key(&mut app, KeyCode::Down, KeyModifiers::NONE);
    assert!(matches!(app.mode, UiMode::Hosts { cursor: 0 }));
}

/// `Host updates` → Enter queues the installer runs; with no hosts it says so instead.
#[test]
fn the_host_updates_row_acts_in_one_keypress() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.mode = UiMode::Settings {
        cursor: SettingKind::ALL
            .iter()
            .position(|k| *k == SettingKind::RemoteUpdates)
            .unwrap(),
        open: None,
    };
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.pending_remote_update.is_none());
    assert!(app.status.contains("no remote hosts"), "{:?}", app.status);
    assert!(
        matches!(app.mode, UiMode::Settings { open: None, .. }),
        "an acting row opens no list: {:?}",
        app.mode
    );
}

/// THE LIST SHOWS WHAT IS CONFIGURED AND WHETHER IT ANSWERS — the fact the one-line Settings
/// value could not carry, and the reason a write-only field was not enough.
#[test]
fn the_host_list_draws_each_host_with_its_state() {
    use agent_manager::remote::{RemoteFleet, RemoteHost};

    let mut app = app_with(Vec::new(), UiMode::Normal);
    let mut named = RemoteHost::new("me@dev-dsk.example.com");
    named.label = Some("devbox".into());
    let bare = RemoteHost::new("192.168.1.40");
    app.settings.hosts = vec![named.clone(), bare.clone()];
    app.remote = RemoteFleet::idle_for_test(vec![named.clone(), bare.clone()]);
    // One host has answered; the other has not, which must read as "connecting" rather than as
    // a host with no sessions.
    app.remote.seed_for_test(
        &named.ssh,
        "/r/registry.json",
        vec![crate::tests::summary_for_host_list()],
    );
    app.begin_hosts();

    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render hosts");
    let screen = screen_text(&terminal);
    assert!(screen.contains("Remote hosts"), "{screen}");
    assert!(screen.contains("devbox"), "the label: {screen}");
    assert!(
        screen.contains("me@dev-dsk.example.com"),
        "and the target it stands for: {screen}"
    );
    assert!(screen.contains("1 session"), "what it answered: {screen}");
    assert!(
        screen.contains("connecting"),
        "a host that has not answered says so: {screen}"
    );
    // The keybar names every key of this surface, which is why the help overlay does not.
    for key in ["a", "e", "r", "d"] {
        assert!(screen.contains(key), "{key} missing: {screen}");
    }
}

/// With nothing configured the list says what to press rather than drawing an empty box.
#[test]
fn an_empty_host_list_says_how_to_add_one() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.begin_hosts();
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render hosts");
    let screen = screen_text(&terminal);
    assert!(screen.contains("no hosts yet"), "{screen}");
    assert!(screen.contains("press a to add one"), "{screen}");
}

/// EVERY FIELD'S WORDS. One mode and one renderer serve add, retarget and relabel, so the TITLE
/// is what tells a human which they opened — a seeded field under the wrong title reads as the
/// wrong action.
#[test]
fn each_host_field_says_which_one_it_is() {
    use crate::mode::HostEdit;
    use crate::render::host_field_words;
    use agent_manager::remote::RemoteHost;

    let mut app = app_with(Vec::new(), UiMode::Normal);
    let mut host = RemoteHost::new("box.invalid");
    host.label = Some("devbox".into());
    app.settings.hosts = vec![host];

    let (title, placeholder, hint) = host_field_words(&app, HostEdit::New);
    assert!(title.contains("Add"), "{title}");
    assert!(placeholder.contains("ssh target"), "{placeholder}");
    assert!(hint.contains("user@host"), "{hint}");

    let (title, placeholder, _) = host_field_words(&app, HostEdit::Target(0));
    assert!(title.contains("ssh target"), "{title}");
    assert!(
        placeholder.contains("box.invalid"),
        "names what it replaces: {placeholder}"
    );

    let (title, placeholder, hint) = host_field_words(&app, HostEdit::Label(0));
    assert!(title.contains("Label"), "{title}");
    assert!(placeholder.contains("box.invalid"), "{placeholder}");
    assert!(hint.contains("empty clears it"), "{hint}");

    // An index the list no longer has is EMPTY WORDS, never a panic: the list can be edited
    // while a field is up.
    for edit in [HostEdit::Target(9), HostEdit::Label(9)] {
        let (title, _, _) = host_field_words(&app, edit);
        assert!(!title.is_empty(), "{edit:?} still has a title");
    }
}

/// A REFUSED EDIT CHANGES NOTHING, and says so. Each arm restores what it touched when the save
/// fails, because a host that polls but was not persisted vanishes on restart with no reason.
#[test]
fn a_host_edit_that_cannot_be_saved_changes_nothing() {
    use agent_manager::remote::{RemoteFleet, RemoteHost};

    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.settings_path = dir.path().join("pmtui.json");
    app.settings.hosts = vec![RemoteHost::new("box.invalid")];
    app.remote = RemoteFleet::idle_for_test(app.settings.hosts.clone());

    // A path under a FILE, so no write here can succeed.
    let blocker = dir.path().join("not-a-dir");
    std::fs::write(&blocker, "x").unwrap();
    app.settings_path = blocker.join("pmtui.json");
    app.begin_hosts();

    handle_key(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        input.insert_str("devbox");
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.status.contains("could not save"), "{:?}", app.status);
    assert_eq!(app.settings.hosts[0].label, None, "the label was restored");

    handle_key(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        for _ in 0..11 {
            input.backspace();
        }
        input.insert_str("other.invalid");
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.status.contains("could not save"), "{:?}", app.status);
    assert_eq!(
        app.settings.hosts[0].ssh, "box.invalid",
        "the target was restored"
    );

    handle_key(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    assert!(app.status.contains("could not save"), "{:?}", app.status);
    assert_eq!(app.settings.hosts.len(), 1, "the host was put back");
    // The fleet still carries it — a failed save must not drop the host from the live list. It
    // never proved polling (and `d` fails its save before reaching `remote.forget` at all).
    assert_eq!(app.remote.hosts().len(), 1, "and is still in the fleet");
}

/// AN EDIT THAT CHANGES NOTHING says so rather than writing the file again, and a target that is
/// already another host's is refused rather than duplicated.
#[test]
fn a_host_edit_is_idempotent_and_refuses_a_duplicate() {
    use agent_manager::remote::{RemoteFleet, RemoteHost};

    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(Vec::new(), UiMode::Normal);
    app.settings_path = dir.path().join("pmtui.json");
    let mut first = RemoteHost::new("one.invalid");
    first.label = Some("one".into());
    app.settings.hosts = vec![first, RemoteHost::new("two.invalid")];
    app.remote = RemoteFleet::idle_for_test(app.settings.hosts.clone());
    app.begin_hosts();

    // The same label again.
    handle_key(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.status.contains("unchanged"), "{:?}", app.status);

    // The same target again.
    handle_key(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.status.contains("unchanged"), "{:?}", app.status);

    // An EMPTY target is refused: a host without one is not reachable.
    handle_key(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        for _ in 0..11 {
            input.backspace();
        }
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.status.contains("needs a target"), "{:?}", app.status);
    assert_eq!(app.settings.hosts[0].ssh, "one.invalid");

    // The OTHER host's target is refused rather than duplicated.
    handle_key(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
    if let UiMode::EditingHost { input, .. } = &mut app.mode {
        for _ in 0..11 {
            input.backspace();
        }
        input.insert_str("two.invalid");
    }
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.status.contains("already a host"), "{:?}", app.status);
    assert_eq!(app.settings.hosts[0].ssh, "one.invalid");
}

/// A WIDE-GLYPH LABEL MUST NOT PUSH THE STATE OFF THE ROW. The label and target columns are sized
/// in terminal columns, so they must be PADDED in columns too: `{:<n$}` pads by chars, which on a
/// double-width label spends n + k columns and let the final clip eat the state word — the one
/// fact the three-column split exists to protect.
#[test]
fn a_wide_glyph_host_label_keeps_the_state_word_on_the_row() {
    use agent_manager::remote::{RemoteFleet, RemoteHost};

    let mut app = app_with(Vec::new(), UiMode::Normal);
    let mut wide = RemoteHost::new("me@dev-dsk.example.com");
    // Twelve double-width glyphs: 12 chars, 24 columns — exactly the label column's cap.
    wide.label = Some("東京開発機箱東京開発機箱".into());
    let mut plain = RemoteHost::new("192.168.1.40");
    plain.label = Some("devbox".into());
    app.settings.hosts = vec![wide.clone(), plain.clone()];
    app.remote = RemoteFleet::idle_for_test(vec![wide.clone(), plain.clone()]);
    app.remote.seed_for_test(
        &wide.ssh,
        "/r/registry.json",
        vec![crate::tests::summary_for_host_list()],
    );
    app.begin_hosts();

    let mut terminal = Terminal::new(TestBackend::new(60, 30)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render hosts");
    let buf = terminal.backend().buffer().clone();
    // ONE CELL IS ONE COLUMN, so a cell INDEX is the column — which is what makes the alignment
    // assertion below a column claim rather than a char one (a wide glyph's second cell holds a
    // blank symbol, so a reconstructed string measures neither).
    let rows: Vec<Vec<String>> = (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect();
    let col_of = |cells: &[String], needle: &str| -> Option<usize> {
        (0..cells.len()).find(|&i| cells[i..].concat().starts_with(needle))
    };
    let row_with = |needle: &str| -> Vec<String> {
        rows.iter()
            .find(|cells| col_of(cells, needle).is_some())
            .unwrap_or_else(|| panic!("no row carries {needle:?}: {rows:#?}"))
            .clone()
    };
    let wide_row = row_with("東");
    // ANCHORED ON THE TARGET, not on the label: `devbox` also names this host in the top bar's
    // unreachable-host warning, which now survives a narrow bar instead of being clipped off it,
    // and that row carries no target column to compare.
    let plain_row = row_with("192.168.1.40");

    assert!(
        col_of(&wide_row, "1 session").is_some(),
        "the state word was clipped off: {}",
        wide_row.concat()
    );
    // The targets line up: char padding over a column-truncated label shifts this one right by a
    // column per wide glyph, and the row's final clip then takes the state word.
    assert_eq!(
        col_of(&wide_row, "me@dev-dsk"),
        col_of(&plain_row, "192.168.1.40"),
        "the target column is ragged: {} / {}",
        wide_row.concat(),
        plain_row.concat()
    );
}

/// THE ZONE ROW OFFERS THE TWO ANSWERS THAT MATTER, and names the offset the system row found —
/// "System" alone does not tell a person whether this box is the UTC one.
#[test]
fn the_time_zone_row_names_the_system_offset_and_commits_utc() {
    use crate::settings::SettingKind;

    let mut app = app_with(Vec::new(), UiMode::Normal);
    let row = app.setting_row(SettingKind::Timezone);
    assert_eq!(row.options.len(), 2, "two answers, not a world list");
    assert_eq!(row.options[1].label, "UTC");
    assert!(
        row.options[0].label.starts_with("System (")
            && row.options[0].label.contains(':')
            && (row.options[0].label.contains('+') || row.options[0].label.contains('-')),
        "the system row names the offset it found: {}",
        row.options[0].label
    );
    assert_eq!(row.current, Some(0), "following the clock is the default");

    // Choosing UTC stores it; choosing System stores ABSENCE, which is what "read the clock" is.
    let utc = row.options[1].clone();
    app.commit_setting(SettingKind::Timezone, &utc);
    assert_eq!(app.settings.tz_offset_secs, Some(0));
    assert_eq!(app.setting_row(SettingKind::Timezone).current, Some(1));

    let system = app.setting_row(SettingKind::Timezone).options[0].clone();
    app.commit_setting(SettingKind::Timezone, &system);
    assert_eq!(
        app.settings.tz_offset_secs, None,
        "absent IS the system row"
    );
}
