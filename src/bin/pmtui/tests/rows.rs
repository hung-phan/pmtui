//! What a session row says and how it degrades: fixed columns, semantic state styling,
//! attention-first groups, optional age/human fields, selection, and click mapping.

use super::*;

fn live_sectioned_app() -> App {
    let mut app = sectioned_app();
    for view in &mut app.projects {
        if view.enabled {
            view.session_live = true;
        }
    }
    app
}

#[test]
fn row_text_has_icon_id_posture_and_tier() {
    let mut v = view("auth-rewrite", Posture::Working, vec![]);
    v.session_live = true;
    let row = project_row_text(&v);
    assert!(row.contains("auth-rewrite"), "{row}");
    assert!(row.contains("working"), "{row}");
    assert!(row.contains("[A]"), "{row}");
}

#[test]
fn mode_tags_remain_visible_and_semantically_distinct() {
    let mut v = view("session", Posture::Working, vec![]);
    v.tier = Some(Tier::Autopilot);
    let autopilot = project_row_detail(&v, 40, 0, ROW_TEST_NOW);
    let tag = autopilot
        .spans
        .iter()
        .find(|span| span.content.contains("[A]"))
        .expect("autopilot tag");
    assert_eq!(tag.style.fg, Some(agent_manager::theme::accent_alt()));
    assert!(tag.style.add_modifier.contains(Modifier::BOLD));

    v.tier = Some(Tier::Standard);
    let standard = project_row_detail(&v, 40, 0, ROW_TEST_NOW);
    let tag = standard
        .spans
        .iter()
        .find(|span| span.content.contains("[S]"))
        .expect("standard tag");
    assert!(tag.style.add_modifier.contains(Modifier::DIM));
}

#[test]
fn age_label_is_compact_exact_and_never_negative() {
    // 3 columns is the whole budget, so the unit ladder has to carry the range
    // without ever widening — and without under-reporting how stale a session is.
    for (secs, want) in [
        (0i64, "0s"),
        (7, "7s"),
        (59, "59s"),
        (60, "1m"),
        (150, "2m"),
        (3_599, "59m"),
        (3_600, "1h"),
        (86_399, "23h"),
        (86_400, "1d"),
        (6 * 86_400, "6d"),
        (7 * 86_400, "1w"),
        (51 * 7 * 86_400, "51w"),
        (365 * 86_400, "1y"),
        (900 * 86_400, "2y"),
    ] {
        let got = age_label(Some(1_000_000), 1_000_000 + secs);
        assert_eq!(got, want, "{secs}s should read {want}");
        assert!(got.chars().count() <= 3, "{got:?} is wider than 3 columns");
    }
    // Nothing has ever run, and a skewed/foreign clock — neither may render a
    // negative age or a wide string.
    assert_eq!(age_label(None, 1_000_000), "—");
    assert_eq!(age_label(Some(2_000_000), 1_000_000), "0s");
    // A corrupt far-past timestamp still fits the column.
    assert_eq!(age_label(Some(0), i64::from(u32::MAX) * 4_000), "99y");
}

#[test]
fn fmt_clock_is_a_fixed_wall_clock_not_a_ticking_age() {
    // User: *"it is better to just display the current timestamp"*. `fmt_clock` renders the
    // FIXED HH:MM:SS an event happened at, so a feed reads as a timestamped log rather than a set
    // of counters climbing every render. Offset passed in, so the format is tested without a zone.
    assert_eq!(fmt_clock(0, 0), "00:00:00", "epoch midnight, UTC");
    assert_eq!(fmt_clock(3_661, 0), "01:01:01", "1h 1m 1s past midnight");
    assert_eq!(fmt_clock(86_399, 0), "23:59:59", "last second of the day");
    // The offset shifts the wall clock and wraps within the day.
    assert_eq!(
        fmt_clock(0, 3_600),
        "01:00:00",
        "a +1h zone reads one hour later"
    );
    assert_eq!(
        fmt_clock(0, -3_600),
        "23:00:00",
        "a -1h zone wraps to the previous day's hour"
    );
    // A negative (skewed/foreign-clock) timestamp saturates rather than panicking.
    assert_eq!(fmt_clock(i64::MIN, 0).len(), 8, "always HH:MM:SS wide");
    // The zone-aware entry point is exactly the pure core at the machine's offset.
    assert_eq!(clock_label(3_661).len(), 8);
}

#[test]
fn row_shows_a_compact_age_and_sheds_it_first_on_a_narrow_pane() {
    // `last_activity` was already loaded and thrown away; the row surfaces it. And it is the FIRST
    // thing shed when the LIST PANE runs out of columns, because the age is context while the NAME
    // is what says which session this is.
    let mut v = view("auth-rewrite", Posture::NeedsYou, vec![]);
    v.last_activity = Some(1_000_000);
    let now = 1_000_000 + 2 * 3_600; // 2h ago

    // The age is on the STATE line, right-aligned to the pane edge so the ages form a column.
    let wide = project_row_detail_text_at(&v, 80, 0, now);
    assert!(wide.contains("2h"), "no age on a roomy state line: {wide}");
    assert!(
        wide.ends_with(" 2h"),
        "the age is not flush right: {wide:?}"
    );

    // It is shed only when the line cannot hold it at all, which no real sidebar width reaches.
    let narrow = project_row_detail_text_at(&v, ROW_AGE_COL_W + ROW_DETAIL_INDENT, 0, now);
    assert!(
        !narrow.contains("2h"),
        "age not shed on a pane with no room: {narrow}"
    );

    // THE IDENTITY LINE IS THE NAME, and nothing competes with it.
    let identity = project_row_text_at(&v, 39);
    assert!(identity.contains("auth-rewrite"), "{identity}");
    assert!(
        !identity.contains("2h"),
        "the age belongs below: {identity}"
    );

    // The state words are never shed.
    let detail = project_row_detail_text_at(&v, 39, 0, now);
    for keep in ["needs you", "[A]"] {
        assert!(detail.contains(keep), "{keep:?} is missing: {detail}");
    }
}

/// THE `user` CHIP CAN NO LONGER BE EVICTED BY THE AGE. The two used to share the identity line,
/// the row is rendered with no wrap so ratatui cuts the TAIL, and the age was pushed first — so an
/// overflowing row kept a nice-to-have and dropped the one chip that explains why a session is not
/// advancing. That shipped, and only the real-tmux `chat_chip_says_the_poll_is_parked` caught it.
/// They are now on DIFFERENT LINES, so the hazard is structural rather than a priority rule, and
/// this test pins that: the chip is on the state line, the age is on the identity line, and no
/// width makes one cost the other.
#[test]
fn the_age_and_the_chat_chip_no_longer_compete_for_the_same_columns() {
    let mut v = view("auth-rewrite", Posture::Monitoring, vec![]);
    v.last_activity = Some(1_000_000);
    v.human_attached = true;
    let now = 1_000_000 + 2 * 3_600; // 2h ago

    for content_w in [39, 45, 80] {
        let identity = project_row_text_at(&v, content_w);
        let detail = project_row_detail_text_at(&v, content_w, 0, now);
        assert!(
            detail.contains("user"),
            "the human-attached chip must survive at {content_w}: {detail}"
        );
        assert!(
            detail.contains("2h"),
            "and so must the age, on the same line: {detail}"
        );
        assert!(
            !identity.contains("user") && !identity.contains("2h"),
            "the identity line carries neither: {identity}"
        );
    }
}

#[test]
fn row_age_never_widens_the_row_past_its_pane() {
    // NEITHER LINE EVER OVERFLOWS ITS PANE, at any width down to nothing — the identity line pads
    // or elides the name to fit, and the state line admits each field against the room left.
    let mut v = view("sixteen-char-idx", Posture::Stuck, vec![]);
    v.last_activity = Some(0);
    v.stops = vec![stop("s1", "publish", RiskClass::Hard)];
    let widest_age = 51 * 7 * 86_400; // `51w`
    // The IDENTITY line fits any pane that can hold its glyph at all.
    for w in ROW_FIXED_W..=48u16 {
        let identity = project_row_line(&v, w, 0);
        assert!(
            identity.width() <= usize::from(w),
            "the identity line is {} wide at {w}: {identity:?}",
            identity.width()
        );
    }
    // The STATE line has a floor, and it is a consequence of the invariant rather than an
    // oversight: the state word and the tier tag are never shed, so below indent + word + tag it
    // cannot fit. That floor is far under the 36-column inner width of the narrowest sidebar the
    // layout ever hands it, so no real pane reaches it.
    for w in 36..=48u16 {
        let state = project_row_detail(&v, w, 0, widest_age);
        assert!(
            state.width() <= usize::from(w),
            "the state line is {} wide at {w}: {state:?}",
            state.width()
        );
    }
    // At a real sidebar width the widest age is still drawn whole.
    let text = project_row_detail_text_at(&v, 41, 0, widest_age);
    assert!(text.contains("51w"), "{text}");
    // The state word is on the row's OTHER line, where no width sheds it.
    assert!(
        project_row_detail_text_at(&v, 41, 0, ROW_TEST_NOW).contains("stuck"),
        "the state line must still say stuck"
    );
}

#[test]
fn rendered_rows_shed_the_age_when_the_list_pane_narrows() {
    // The same shedding through the REAL render path, so the pane-width arithmetic
    // (`area.width` minus the borders and the `> ` marker) is under test too.
    //
    // `last_activity: None` renders the age as `—`, which makes the assertion
    // independent of the wall clock `render_sessions` reads; both widths are below
    // `NARROW_W`, so the list has the frame to itself and no preview `—` placeholder
    // can be mistaken for the age column.
    let mut v = view("auth-rewrite", Posture::Working, vec![]);
    v.session_live = true;
    v.last_activity = None;
    let mut app = app_with(vec![v], UiMode::Normal);
    app.status = String::new();

    // 49 cols: list pane 49 → 45 inner ≥ ROW_AGE_W, so the age is drawn.
    let mut terminal = Terminal::new(TestBackend::new(49, 12)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render 49");
    let roomy = screen_text(&terminal);
    assert!(roomy.contains('—'), "no age column at 49 cols: {roomy}");

    // 43 cols: THE AGE NOW SURVIVES HERE, and that is the point of the two-line row. It used to
    // be shed at this width because the status word and the tier tag were fixed fields on the same
    // line; with them moved down, the only thing the age competes with is the name.
    let mut terminal = Terminal::new(TestBackend::new(43, 12)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render 43");
    let tight = screen_text(&terminal);
    assert!(tight.contains('—'), "the age was shed at 43 cols: {tight}");
    // Both of the row's lines are on screen: the name on the identity line, the state word on the
    // one under it.
    assert!(
        tight.contains("auth-rewrite") && tight.contains("working"),
        "the row itself was shed instead: {tight}"
    );
}

#[test]
fn the_rows_trailing_widths_still_add_up_to_the_age_threshold() {
    // The one piece of arithmetic every shedding test depends on, asserted instead of
    // trusted: the age is affordable exactly when the fixed head and the age itself fit.
    // (It used to include a trailing severity badge's four columns. There is no badge at
    // all now, which is why this got narrower rather than why the test got weaker.)
    assert_eq!(ROW_AGE_W, ROW_FIXED_W + ROW_AGE_COL_W);
    // …and every posture word FITS the 13-column label field — the constraint a new or
    // renamed posture could quietly break, since `truncate` would then clip a character and
    // the row would read `monitorin…`. Checked rather than trusted, because that field's
    // width is part of the `ROW_FIXED_W` asserted just above.
    for p in [
        Posture::Fresh,
        Posture::Working,
        Posture::Monitoring,
        Posture::NeedsYou,
        Posture::Running,
        Posture::Stuck,
        Posture::Done,
    ] {
        assert!(
            p.label().chars().count() <= 13,
            "{p:?}'s label does not fit the row: {:?}",
            p.label()
        );
    }
}

#[test]
fn attention_row_uses_a_semantic_foreground_without_a_fill() {
    // TWO rows, with selection deliberately on the calm one, so the attention style is
    // measured independently from the selected-row background.
    let mut calm = view("calm-one", Posture::Monitoring, vec![]);
    calm.session_live = true;
    let asking = view("asking", Posture::NeedsYou, vec![]);
    let mut app = app_with(vec![calm, asking.clone()], UiMode::Normal);
    app.selected = 0;
    let mut terminal = Terminal::new(TestBackend::new(120, 12)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render");

    let label = styles_under(&terminal, "needs you").expect("no needs-you row");
    for (fg, m) in &label {
        assert_eq!(
            *fg,
            agent_manager::theme::soft(),
            "the label lost its hue: {label:?}"
        );
        assert!(
            m.contains(Modifier::BOLD) && !m.contains(Modifier::REVERSED),
            "attention should be strong text, not a filled banner: {label:?}"
        );
    }
    // The id is ORDINARY TEXT, and attention must not turn it into a filled state label: which
    // session is shouting has to be readable without depending on a hue.
    let id = project_row_line(&asking, 80, 0)
        .spans
        .into_iter()
        .find(|span| span.content.contains("asking"))
        .expect("no id span");
    assert!(
        id.style.fg == Some(attention::text())
            && !id.style.add_modifier.contains(Modifier::REVERSED),
        "the id was hued or picked up attention fill: {id:?}"
    );
    // And the unselected calm row is untouched.
    let calm = styles_under(&terminal, "monitoring").expect("no calm row");
    assert!(calm.iter().all(|(_, m)| !m.contains(Modifier::REVERSED)));
}

#[test]
fn every_secondary_label_keeps_the_same_left_aligned_field() {
    let attention = project_row_detail(&view("x", Posture::NeedsYou, vec![]), 80, 0, ROW_TEST_NOW)
        .spans
        .into_iter()
        .find(|s| s.content.contains("needs you"))
        .expect("the attention label span");
    assert!(
        !attention.style.add_modifier.contains(Modifier::REVERSED),
        "the calm rail must not reverse-fill status fields: {attention:?}"
    );
    assert_eq!(
        attention.content.as_ref(),
        "needs you",
        "the state word is the line's own first field, not a padded column"
    );

    let mut calm_view = view("y", Posture::Monitoring, vec![]);
    calm_view.session_live = true;
    let calm = project_row_detail(&calm_view, 80, 0, ROW_TEST_NOW)
        .spans
        .into_iter()
        .find(|s| s.content.contains("monitoring"))
        .expect("the calm label span");
    assert!(!calm.style.add_modifier.contains(Modifier::REVERSED));
    assert!(
        !calm.content.starts_with(' '),
        "a calm label should stay left-aligned: {:?}",
        calm.content
    );
}

#[test]
fn hard_and_soft_rows_use_restrained_semantic_text() {
    // ON THE BUILT LINES, not the screen. The state word's own span carries the style, and a screen
    // lookup cannot be scoped to the sidebar: the PREVIEW pane's title names the selected session
    // and its head repeats the state word, both on screen rows the sidebar shares — so a search by
    // text read the preview's styling and reported it as the row's.
    let hard = project_row_detail(&view("wedged", Posture::Stuck, vec![]), 41, 0, ROW_TEST_NOW)
        .spans
        .into_iter()
        .find(|s| s.content.contains("stuck"))
        .expect("no stuck word");
    assert_eq!(hard.style.fg, Some(agent_manager::theme::hard()));
    assert!(hard.style.add_modifier.contains(Modifier::BOLD));
    assert!(!hard.style.add_modifier.contains(Modifier::REVERSED));

    let soft = project_row_detail(
        &view("asking", Posture::NeedsYou, vec![]),
        41,
        0,
        ROW_TEST_NOW,
    )
    .spans
    .into_iter()
    .find(|s| s.content.contains("needs you"))
    .expect("no needs-you word");
    assert_eq!(soft.style.fg, Some(agent_manager::theme::soft()));
    assert!(soft.style.add_modifier.contains(Modifier::BOLD));
    assert!(!soft.style.add_modifier.contains(Modifier::REVERSED));
}

#[test]
fn semantic_states_do_not_change_the_fixed_row_width() {
    let mut offline = view("offline", Posture::Working, vec![]);
    offline.session_live = false;
    let states = [
        view("hard", Posture::Stuck, vec![]),
        view("soft", Posture::NeedsYou, vec![]),
        view("live", Posture::Working, vec![]),
        view("calm", Posture::Monitoring, vec![]),
        offline,
    ];
    for v in states {
        for w in 24u16..=64 {
            let row = project_row_line(&v, w, 0);
            assert!(
                row.width() <= usize::from(w).max(usize::from(ROW_FIXED_W)),
                "{} overflows at {w}: {} cols",
                v.id,
                row.width()
            );
        }
    }
}

#[test]
fn wide_display_names_keep_the_status_and_tier_on_the_floor_width_row() {
    // Up to ~125 terminal columns the list pane sits at its 44-column floor, which leaves the
    // row exactly its fixed head. A display name is measured in terminal cells, not chars, so
    // CJK and emoji names cannot push the status label or tier tag past the pane edge.
    let content_w = sessions_width(100).saturating_sub(8);
    assert_eq!(content_w, 36, "the 44-column sidebar's inner width");
    for name in [
        "发布协调工作流程",
        "发布协调工作流程发布协调工作流程",
        "🚀 release 🚀🚀🚀🚀🚀🚀",
        "⚠\u{fe0f}⚠\u{fe0f} production hotfix release",
        "❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}❤\u{fe0f}",
    ] {
        for (tier, tag) in [(Tier::Autopilot, "[A]"), (Tier::Standard, "[S]")] {
            let mut v = view("wide", Posture::NeedsYou, vec![]);
            v.display_name = Some(name.into());
            v.tier = Some(tier);
            v.session_live = true;
            let row = project_row_line(&v, content_w, 0);
            let text: String = row.spans.iter().map(|span| span.content.as_ref()).collect();
            assert_eq!(row.width(), usize::from(content_w), "{text}");
            let detail = project_row_detail_text_at(&v, content_w, 0, ROW_TEST_NOW);
            assert!(detail.starts_with("    needs you"), "{detail}");
            assert!(detail.contains(tag), "{detail}");
        }
    }

    let mut app = app_with(
        vec![view("wide", Posture::NeedsYou, vec![])],
        UiMode::Normal,
    );
    app.projects[0].display_name = Some("发布协调工作流程发布协调工作流程".into());
    app.projects[0].session_live = true;
    let rows = session_rows(&app, 100, 20);
    // The test buffer reads a wide glyph's trailing cell back as a blank, so match one glyph.
    let at = rows
        .iter()
        .position(|row| row.contains('发'))
        .unwrap_or_else(|| panic!("wide name never rendered: {rows:#?}"));
    let detail = &rows[at + 1];
    assert!(
        detail.contains("needs you") && detail.contains("[A]"),
        "{detail}"
    );
}

#[test]
fn a_driven_row_wears_no_special_colour_on_its_id() {
    let mut v = view("driven", Posture::Working, vec![]);
    v.tier = Some(Tier::Autopilot);
    v.session_live = true;
    let first = project_row_line(&v, 80, 0);
    let second = project_row_line(&v, 80, 0);
    assert_eq!(
        first, second,
        "row styling must not depend on wall-clock phase"
    );
    let id = first
        .spans
        .iter()
        .find(|span| span.content.contains("driven"))
        .expect("id span");
    // Cyan here used to seed a TachyonFX hue sweep. The sweep is gone, so an autopilot id reads
    // exactly like a standard one — the lane, the `[A]` tag and `control pmd` carry that fact.
    let standard = view("plain", Posture::Working, vec![]);
    let plain = project_row_line(&standard, 80, 0);
    let plain_id = plain
        .spans
        .iter()
        .find(|span| span.content.contains("plain"))
        .expect("id span");
    assert_eq!(id.style.fg, Some(attention::text()));
    assert_eq!(
        id.style.fg, plain_id.style.fg,
        "a driven row's id is coloured differently from a standard one"
    );
    // RGB in a row is EXPECTED now: every colour comes from the active opaline theme, which is a real
    // palette rather than the terminal's sixteen slots. What must not come back is a colour invented
    // at the call site, and `theme::text()` above is the assertion that it did not.
}

#[test]
fn the_cursor_follows_the_session_when_a_refresh_reorders_the_list() {
    // SEEN LIVE, one keystroke after the sections landed: `p` on the top row moved it into
    // PAUSED, the refresh re-sorted, and the cursor stayed on index 0 — which was now a
    // DIFFERENT session. A reflex second `p` would have paused that one.
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_tier(dir.path(), "zbot", Tier::Autopilot);
    // A second row that sorts ABOVE `zbot` once `zbot` is paused (paused is the last section),
    // so a stale index would land on it.
    let (_, _) = (
        {
            let mut reg = Registry::load(&reg_path).unwrap();
            reg.projects.push(ProjectEntry {
                instance_id: None,
                id: "other".into(),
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
                cadence_s: Some(300),
            });
            reg.save(&reg_path).unwrap();
            seed_agent_loop(
                &ProjectPaths::for_session(&root, "other"),
                Tier::Autopilot,
                Engine::Claude,
                Engine::Claude,
                None,
                "goal",
                Some(300),
                1000,
            )
            .unwrap();
        },
        (),
    );

    let mut app = App::new(reg_path, "pm-test".into());
    let bot = app
        .projects
        .iter()
        .position(|v| v.id == "zbot")
        .expect("seeded");
    app.projects[bot].posture = Posture::NeedsYou;
    app.projects.sort_by(row_order);
    let bot = app
        .projects
        .iter()
        .position(|v| v.id == "zbot")
        .expect("attention row sorted first");
    app.selected = bot;

    handle_key(&mut app, KeyCode::Char('p'), KeyModifiers::NONE);

    assert_eq!(
        app.selected_view().map(|v| v.id.as_str()),
        Some("zbot"),
        "the cursor must stay on the session the human acted on, not on its old index"
    );
    // NOT VACUOUS, by a different proof than it used to be. Pausing used to move the row to the
    // `PAUSED` section, so "the index changed" showed the cursor had tracked it. A section is now a
    // MACHINE and pausing does not change one, so what is asserted instead is that the action and
    // its refresh really ran — the cursor surviving a refresh is the claim, and a refresh that did
    // nothing could not break it. Reordering itself is covered by
    // `rows_within_a_machine_run_newest_active_first` and
    // `the_sort_and_the_screen_agree_on_row_order`.
    assert!(
        app.selected_view().is_some_and(|v| !v.enabled),
        "the pause never landed, so no refresh was exercised"
    );
}

#[test]
fn refresh_resets_preview_state_when_the_selected_session_disappears() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_tier(dir.path(), "removed", Tier::Standard);
    Registry::update(&reg_path, |registry| {
        registry.projects.push(ProjectEntry {
            instance_id: None,
            id: "remaining".into(),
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
    })
    .unwrap();
    seed_agent_loop(
        &ProjectPaths::for_session(&root, "remaining"),
        Tier::Standard,
        Engine::Claude,
        Engine::Claude,
        None,
        "",
        None,
        1_000,
    )
    .unwrap();

    let mut app = App::new(reg_path.clone(), "pm-test".into());
    app.selected = app
        .projects
        .iter()
        .position(|view| view.id == "removed")
        .expect("removed row selected");
    app.detail_scroll = 42;
    app.detail_max.set(120);
    app.pending_first_chat = Some("removed".into());
    app.armed_drains_left = Some(3);
    Registry::update(&reg_path, |registry| {
        registry.projects.retain(|entry| entry.id != "removed");
    })
    .unwrap();

    app.refresh();

    assert_eq!(
        app.selected_view().map(|view| view.id.as_str()),
        Some("remaining")
    );
    assert_eq!(app.detail_scroll, 0);
    assert_eq!(app.detail_max.get(), 0);
    assert!(app.pending_first_chat.is_none() && app.armed_drains_left.is_none());
}

#[test]
fn the_list_is_sectioned_by_machine_with_one_header_each() {
    // Asserted on the RENDERED rows, in order, because the whole feature is about what sits
    // above what — a `contains` over the flattened screen would pass on a list with the
    // header in the wrong place or the rows under the wrong one.
    let mut app = live_sectioned_app();
    // The fixture's four rows are all local; give one of them a machine so there are two sections.
    let away = app
        .projects
        .iter()
        .position(|v| v.id == "mine")
        .expect("the fixture's standard row");
    app.projects[away].host = Some("devbox".into());
    app.projects.sort_by(row_order);
    let rows = session_rows(&app, 100, 24);
    let ix = |needle: &str| {
        rows.iter()
            .position(|r| r.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} never rendered: {rows:#?}"))
    };

    // Each section names its machine and counts its rows, and the needy count rides the header
    // that holds the needy row.
    assert!(
        rows[ix("THIS MACHINE")].contains("(3) \u{b7} 1 need you"),
        "{rows:#?}"
    );
    // The HEADER form, with its count: `@devbox` also appears in the PREVIEW head of the selected
    // row, so a bare `@devbox` matches twice. (It is no longer on the row itself.)
    assert!(
        !rows[ix("@devbox (1)")].contains("need you"),
        "the other machine has no needy row: {rows:#?}"
    );

    // This machine first, and every row sits under its own machine's header.
    assert!(ix("THIS MACHINE") < ix("asking"), "{rows:#?}");
    assert!(ix("asking") < ix("@devbox (1)"), "{rows:#?}");
    assert!(ix("@devbox (1)") < ix("mine"), "{rows:#?}");
    for header in ["THIS MACHINE", "@devbox (1)"] {
        assert_eq!(
            rows.iter().filter(|r| r.contains(header)).count(),
            1,
            "duplicate {header:?} header: {rows:#?}"
        );
    }
    // And the retired sections are gone rather than merely unused.
    for gone in ["NEEDS YOU", "AUTOPILOT (", "STANDARD (", "PAUSED / OFFLINE"] {
        assert!(
            !rows.iter().any(|r| r.contains(gone)),
            "{gone:?} is still drawn: {rows:#?}"
        );
    }
}

/// WHAT A NEEDY ROW IS ACTUALLY GUARANTEED, measured on a list that OVERFLOWS.
///
/// `AGENTS.md` claimed "an attention row and the selection are never scrolled out of sight" and
/// `docs/SPEC.md` had been strengthened to a MUST. NEITHER WAS EVER IMPLEMENTED: `ls.select` is the
/// list's only scroll control and ratatui scrolls to the SELECTION alone, so with eight sessions in
/// a fifteen-row tier and the selection below the needy row, the needy row and its whole section
/// header scroll off the top. That was equally true before this change — urgency put the needy row
/// at the top of the list, which is not the same as on the screen — and it is unachievable in
/// general, because a short viewport cannot hold two rows far apart.
///
/// So this holds what the code really gives: the needy row is FIRST inside its machine (which is
/// what `row_order`'s attention key is for, and the reason it beats the activity key), and it is
/// accounted for at every width by the status bar and by its machine's header. See
/// `docs/decisions.md`.
#[test]
fn a_needy_row_is_first_in_its_machine_and_always_accounted_for() {
    let mut app = live_sectioned_app();
    for i in 0..4 {
        let mut filler = agent_loop_view(&format!("filler-{i}"));
        filler.session_live = true;
        filler.last_activity = Some(9_000 + i);
        app.projects.push(filler);
    }
    // The needy row is the LEAST recently active, so activity order alone would sort it LAST.
    if let Some(v) = app.projects.iter_mut().find(|v| v.id == "asking") {
        v.last_activity = Some(1);
    }
    app.projects.sort_by(row_order);
    assert_eq!(
        app.projects.first().map(|v| v.id.as_str()),
        Some("asking"),
        "the needy row must sort first in its machine however stale it is"
    );

    // Selection on the needy row: it and the selection are both on screen, which is the case the
    // human lands in when they act on what the status bar told them about.
    app.selected = 0;
    let mut terminal = Terminal::new(TestBackend::new(NARROW_W, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("asking"), "{screen}");
    assert!(screen.contains("1 need you"), "{screen}");

    // Selection far below it: the row itself scrolls away — the honest limit — but the fleet-wide
    // count in the status bar still says a session is waiting. That count is what makes the
    // session findable, and it is the one thing no width or scroll position can take away.
    app.selected = app.projects.len() - 1;
    let mut terminal = Terminal::new(TestBackend::new(NARROW_W, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(
        screen.contains("\u{25d0} 1"),
        "the status bar lost the fleet's needy count: {screen}"
    );
}

/// THE SECTION IS THE MACHINE, AND THE STATE IS ON THE ROW. Grouping was by urgency, which
/// scattered one machine's sessions across four sections and answered "what is wrong" rather than
/// "whose box is this". The state word and its colour carry what the sections used to.
#[test]
fn a_rows_section_is_the_machine_it_lives_on() {
    let mut v = view("session", Posture::Working, vec![]);
    v.mode = Mode::AgentLoop;
    v.tier = Some(Tier::Autopilot);
    v.session_live = true;
    assert_eq!(
        row_group(&v),
        None,
        "a local row is in this machine's section"
    );

    v.host = Some("devbox".into());
    assert_eq!(row_group(&v), Some("devbox"));

    // NONE OF THESE MOVE A ROW ANY MORE. Each used to pick a different section; each is now a word
    // and a hue on the row's own second line.
    for posture in [Posture::NeedsYou, Posture::Working, Posture::Stuck] {
        v.posture = posture;
        for live in [true, false] {
            v.session_live = live;
            for enabled in [true, false] {
                v.enabled = enabled;
                assert_eq!(
                    row_group(&v),
                    Some("devbox"),
                    "{posture:?} live={live} enabled={enabled} left its machine's section"
                );
            }
        }
    }

    // And a dead LOCAL terminal still says `offline` on the row, in whatever mode.
    let mut local = view("gone", Posture::Working, vec![]);
    local.mode = Mode::AgentLoop;
    local.session_live = false;
    for (tier, tag) in [(Tier::Autopilot, "[A]"), (Tier::Standard, "[S]")] {
        local.tier = Some(tier);
        let text = project_row_detail_text_at(&local, 39, 0, ROW_TEST_NOW);
        assert!(text.contains("offline") && text.contains(tag), "{text}");
    }
}

/// THE HEADER CARRIES THE NEEDY COUNT, which is what replaces the retired `NEEDS YOU` section as
/// the place needy sessions are accounted for (`docs/decisions.md`, "No VERDICT row").
#[test]
fn a_machines_header_says_how_many_of_its_sessions_want_a_human() {
    let mut needy = view("waiting", Posture::NeedsYou, vec![]);
    needy.mode = Mode::AgentLoop;
    needy.tier = Some(Tier::Autopilot);
    needy.session_live = true;
    let mut calm = view("busy", Posture::Working, vec![]);
    calm.mode = Mode::AgentLoop;
    calm.tier = Some(Tier::Autopilot);
    calm.session_live = true;

    let app = app_with(vec![needy, calm.clone()], UiMode::Normal);
    let rows = session_rows(&app, 100, 20);
    assert!(
        rows.iter()
            .any(|r| r.contains("THIS MACHINE (2)") && r.contains("1 need you")),
        "{rows:#?}"
    );

    // No needy session, no count — the header does not say "0 need you".
    let app = app_with(vec![calm], UiMode::Normal);
    let rows = session_rows(&app, 100, 20);
    assert!(
        rows.iter().any(|r| r.contains("THIS MACHINE (1)")),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|r| r.contains("need you")), "{rows:#?}");
}

/// ONE SECTION PER MACHINE, this one first. `Option` orders `None` before `Some`, which is why the
/// sort key and the drawn order cannot disagree about it.
#[test]
fn each_machine_gets_one_section_and_this_one_comes_first() {
    let mut local = view("here", Posture::Working, vec![]);
    local.session_live = true;
    let mut beta = view("on-beta", Posture::Working, vec![]);
    beta.host = Some("beta".into());
    let mut alpha = view("on-alpha", Posture::Working, vec![]);
    alpha.host = Some("alpha".into());
    let mut alpha2 = view("on-alpha-too", Posture::Working, vec![]);
    alpha2.host = Some("alpha".into());

    let views = vec![beta, alpha, local, alpha2];
    assert_eq!(
        row_groups(&views),
        vec![None, Some("alpha".to_string()), Some("beta".to_string())],
        "this machine first, then each host once, by name"
    );

    let mut app = app_with(views, UiMode::Normal);
    app.projects.sort_by(row_order);
    let rows = session_rows(&app, 100, 40);
    let at = |needle: &str| {
        rows.iter()
            .position(|r| r.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not drawn: {rows:#?}"))
    };
    assert!(at("THIS MACHINE (1)") < at("@alpha (2)"), "{rows:#?}");
    assert!(at("@alpha (2)") < at("@beta (1)"), "{rows:#?}");
    assert!(at("here") < at("on-alpha"), "{rows:#?}");
}

/// MOST RECENTLY ACTIVE FIRST, and a row that never reported goes LAST rather than to the top.
#[test]
fn rows_within_a_machine_run_newest_active_first() {
    let mut old = view("quiet", Posture::Working, vec![]);
    old.last_activity = Some(1_000);
    let mut recent = view("busy", Posture::Working, vec![]);
    recent.last_activity = Some(9_000);
    let mut never = view("fresh", Posture::Working, vec![]);
    never.last_activity = None;

    let mut views = vec![never, old, recent];
    views.sort_by(row_order);
    assert_eq!(
        ids(&views),
        ["busy", "quiet", "fresh"],
        "newest first, and never-reported last"
    );
}

#[test]
fn only_the_sections_that_have_rows_get_a_header() {
    // A header for an empty section would be a promise of rows that are not there, and on a
    // short pane it would spend a row saying nothing.
    let mut app = live_sectioned_app();
    app.projects.retain(|v| v.id == "mine");
    let rows = session_rows(&app, 100, 20);
    assert!(
        rows.iter().any(|r| r.contains("THIS MACHINE (1)")),
        "{rows:#?}"
    );
    for absent in ["NEEDS YOU", "AUTOPILOT", "PAUSED / OFFLINE", "@"] {
        assert!(
            !rows.iter().any(|r| r.contains(absent)),
            "{absent} header drawn with no rows: {rows:#?}"
        );
    }
    // …and an empty list draws no headers at all.
    let empty = app_with(vec![], UiMode::Normal);
    let rows = session_rows(&empty, 100, 20);
    for absent in ["NEEDS YOU", "AUTOPILOT", "STANDARD", "PAUSED / OFFLINE"] {
        assert!(
            !rows.iter().any(|r| r.contains(absent)),
            "{absent} header on an empty list: {rows:#?}"
        );
    }
}

#[test]
fn the_gutter_lands_on_the_selected_row_not_a_header() {
    // The headers are LIST ITEMS, so `app.selected` (which indexes `projects`) is no longer
    // the item index — every header above the selection shifts it down. Get that mapping
    // wrong and the `▸` marks a header, or worse, the wrong session.
    let mut app = live_sectioned_app();
    for (i, expect) in [(0, "driven"), (1, "mine"), (2, "stopped"), (3, "asking")] {
        app.selected = i;
        let rows = session_rows(&app, 100, 20);
        let marked: Vec<&String> = rows.iter().filter(|r| r.contains('\u{25b8}')).collect();
        assert_eq!(marked.len(), 1, "exactly one gutter: {rows:#?}");
        assert!(
            marked[0].contains(expect),
            "selected {expect:?} but the gutter is on {:?}",
            marked[0]
        );
    }
}

/// EVERY ROW IS TWO LINES, AND THE SECOND ONE IS THE SEPARATOR. The blank line this started as
/// (user: *"i want the row have more space"*) now carries the row's state cluster, so a section's
/// rows never touch and the gap before the next header is the last row's own state line.
#[test]
fn every_row_is_followed_by_its_own_state_line() {
    let app = live_sectioned_app();
    let rows = session_rows(&app, 100, 40);
    let ids: Vec<String> = app.projects.iter().map(|v| v.id.clone()).collect();
    let is_row = |line: &String| ids.iter().any(|id| line.contains(id.as_str()));

    // No two identity lines are adjacent: each is followed by its own state line.
    for pair in rows.windows(2) {
        let [first, second] = pair else { continue };
        if is_row(first) && is_row(second) {
            panic!("two rows with no state line between: {first:?} then {second:?}");
        }
    }
    // A header is preceded by exactly ONE line that is not an identity line — the previous
    // section's last state line — so the sections are separated once, not twice.
    for (i, row) in rows.iter().enumerate() {
        if i > 0
            && (row.contains("AUTOPILOT") || row.contains("STANDARD") || row.contains("PAUSED"))
        {
            assert!(
                !is_row(&rows[i - 1]),
                "a header sits straight on a row: {row:?}"
            );
            assert!(
                i < 2 || !rows[i - 2].trim().is_empty(),
                "the gap above {row:?} is two lines"
            );
        }
    }
}

/// THE ROW FILLS THE WIDTH IT IS GIVEN, and the name is the field that absorbs the slack.
///
/// MEASURED before this: at the 52-column sidebar the row stopped six columns short of the pane,
/// because every field was fixed — so the right edge was never reached, the ages did not line up
/// down the list, and a depth-2 child elided `autopilot-docs` to `autopilot-d…` while those six
/// columns sat empty two fields to its right.
#[test]
fn the_row_spends_every_spare_column_on_the_name_and_ends_at_the_right_edge() {
    let mut v = view("autopilot-docs", Posture::Monitoring, vec![]);
    v.session_live = true;
    v.last_activity = Some(ROW_TEST_NOW - 60);

    // The whole row is exactly the width it was handed, at every width in the band…
    for content_w in 36..=46 {
        let text = project_row_text_at(&v, content_w);
        assert_eq!(
            text_cols(&text),
            usize::from(content_w),
            "a {content_w}-column row drew {:?}",
            text
        );
    }

    // …and the slack goes to the NAME, which is what stops an indented child from eliding.
    let narrow = project_row_line(&v, 39, 2);
    let wide = project_row_line(&v, 45, 2);
    let name_of = |line: &Line<'static>| -> String {
        line.spans
            .iter()
            .find(|s| s.content.contains("autopilot"))
            .map(|s| s.content.to_string())
            .expect("the name span")
    };
    assert!(
        text_cols(&name_of(&wide)) > text_cols(&name_of(&narrow)),
        "the extra width did not reach the name: {:?} vs {:?}",
        name_of(&narrow),
        name_of(&wide)
    );
    assert!(
        name_of(&wide).contains("autopilot-docs"),
        "a depth-2 child still elides at the cap: {:?}",
        name_of(&wide)
    );

    // THE STATE LINE ENDS WITH THE AGE, flush to the pane edge, which is what makes the ages a
    // column you can read down.
    let state = project_row_detail_text_at(&v, 41, 0, ROW_TEST_NOW);
    assert!(state.ends_with(" 1m"), "{state:?}");
}

/// THE SELECTED ROW'S BAND INCLUDES ITS GAP. Spaced rows turned the selection into a thin stripe
/// with air on both sides; the fill carries one row down so it reads as one block. The two lines
/// must cover the SAME columns, or the band looks like a misdrawn rectangle.
#[test]
fn the_selected_rows_band_covers_its_own_gap_to_the_same_width() {
    let app = live_sectioned_app();
    let selected = app.projects[app.selected].id.clone();
    let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render");
    let buf = terminal.backend().buffer();
    let sel_bg = agent_manager::theme::selection_bg();
    let filled = |y: u16| -> Vec<u16> {
        (buf.area.left()..buf.area.right())
            .filter(|x| buf.cell((*x, y)).is_some_and(|c| c.bg == sel_bg))
            .collect()
    };
    // BY THE GUTTER AND the id: the preview pane's own title names the selected session too, and
    // matching on the id alone found that border row and reported an empty band.
    let row_y = (buf.area.top()..buf.area.bottom())
        .find(|y| {
            let text: String = (buf.area.left()..buf.area.right())
                .map(|x| buf.cell((x, *y)).map_or(" ", |c| c.symbol()).to_string())
                .collect();
            text.contains(attention::GUTTER) && text.contains(&selected)
        })
        .expect("the selected row is on screen");

    let row = filled(row_y);
    let band = filled(row_y + 1);
    assert!(!row.is_empty(), "the selected row carries no fill");
    assert_eq!(
        row, band,
        "the band under the selected row must cover the same columns as the row"
    );
    // And it stops there: the row ABOVE the selection is not part of the band.
    assert!(
        filled(row_y - 1).is_empty(),
        "the fill leaked onto the line above the selected row"
    );
}

#[test]
fn click_hits_follow_rows_across_all_group_headers() {
    let app = live_sectioned_app();
    let mut terminal = Terminal::new(TestBackend::new(100, 20)).unwrap();
    terminal.draw(|f| render(f, &app)).expect("render");
    let screen = screen_rows(&terminal);
    let hits = app.row_hits.borrow();
    // TWO SCREEN ROWS PER SESSION — its name and the state line under it — because both are the
    // same row to the eye and a click on either selects that session. Adjacent, and the first of
    // the pair is the one that carries the id.
    assert_eq!(hits.len(), app.projects.len() * 2, "{hits:?}");
    // SCREEN order, not project order: the sections decide where a row is drawn.
    let mut seen: Vec<usize> = hits.chunks(2).map(|pair| pair[0].1).collect();
    seen.sort_unstable();
    assert_eq!(
        seen,
        (0..app.projects.len()).collect::<Vec<_>>(),
        "every session is clickable exactly once: {hits:?}"
    );
    for pair in hits.chunks(2) {
        let [(name_y, project_index), (state_y, state_pi)] = pair else {
            panic!("a session has no name/state pair: {pair:?}");
        };
        let project_index = *project_index;
        assert_eq!(
            *state_pi, project_index,
            "a session's two rows must map to the same project: {hits:?}"
        );
        assert_eq!(
            *state_y,
            name_y + 1,
            "a session's two clickable rows must be adjacent: {hits:?}"
        );
        let row = &screen[usize::from(*name_y)].0;
        assert!(
            row.contains(&app.projects[project_index].id),
            "row {name_y} maps to project {project_index}, but rendered {row:?}"
        );
        // And the state line is the one a click used to fall through: it carries the state word,
        // never the name.
        let state = &screen[usize::from(*state_y)].0;
        assert!(
            !state.contains(&app.projects[project_index].id),
            "row {state_y} is the state line, but rendered the name: {state:?}"
        );
    }
    for (y, (row, _)) in screen.iter().enumerate() {
        // THE HEADERS THAT ARE ACTUALLY DRAWN. This loop still named the four retired urgency
        // sections, so its body never ran and the header-not-selectable guard went untested —
        // `item_to_proj.push(Some(i))` for a header would have passed. Found by review.
        if ["THIS MACHINE (", "@devbox ("]
            .iter()
            .any(|header| row.contains(header))
        {
            assert!(
                hits.iter().all(|(hit_y, _)| usize::from(*hit_y) != y),
                "header row {y} became clickable: {row:?}"
            );
        }
    }
}

#[test]
fn the_sort_and_the_screen_agree_on_row_order() {
    // ANTI-DRIFT across the one seam this feature has: `render_sessions` groups the rows it is
    // handed, and `refresh` sorts them — two independent orderings that MUST match, or `j`
    // walks the list in an order the screen does not show. (They are only linked by both
    // using `row_group`, which is exactly the kind of link that rots.)
    // A FIXTURE THAT EXERCISES BOTH NEW KEYS. `live_sectioned_app`'s four rows are all local and
    // all share one `last_activity`, so every new key was fully TIED and this guard could not have
    // caught a disagreement about either. Found by review. Two machines and four distinct
    // activities, with the needy row deliberately the LEAST recently active so the attention key
    // is load-bearing too.
    let mut app = live_sectioned_app();
    for (i, v) in app.projects.iter_mut().enumerate() {
        v.last_activity = Some(100 + i as i64 * 10);
        if i % 2 == 1 {
            v.host = Some("devbox".into());
        }
    }
    if let Some(v) = app
        .projects
        .iter_mut()
        .find(|v| v.posture.needs_attention())
    {
        v.last_activity = Some(1);
        v.host = None;
    }
    let mut sorted = app.projects.clone();
    sorted.sort_by(row_order);
    // The WHOLE pipeline `refresh` runs, not half of it: the lineage pass reorders within a group,
    // so a test that stopped at the sort would stop checking the thing most likely to drift.
    arrange_lineage(&mut sorted);
    let sorted_app = App {
        projects: sorted.clone(),
        ..app
    };
    let rows = session_rows(&sorted_app, 100, 20);
    let on_screen: Vec<String> = rows
        .iter()
        .filter_map(|r| {
            sorted
                .iter()
                .find(|v| r.contains(v.id.as_str()))
                .map(|v| v.id.clone())
        })
        .collect();
    let by_sort: Vec<String> = sorted.iter().map(|v| v.id.clone()).collect();
    assert_eq!(
        on_screen, by_sort,
        "the sort order and the drawn order differ, so j/k would jump"
    );

    // AND THE SECTION ORDER ITSELF, directly. The comparison above cannot see a disagreement
    // between `row_groups` and `row_order`'s first key, because it runs `arrange_lineage` — which
    // reads `row_groups` — over its own expectation, so a change to the group order moves BOTH
    // sides together. Measured: reversing `row_groups` left that assertion passing. This one is
    // the seam's real guard — the sections as the screen lays them out, against the order the
    // sorted rows arrive in.
    let groups_from_sort: Vec<Option<String>> = {
        let mut seen: Vec<Option<String>> = Vec::new();
        let mut by_order = app.projects.clone();
        by_order.sort_by(row_order);
        for v in &by_order {
            if !seen.contains(&v.host) {
                seen.push(v.host.clone());
            }
        }
        seen
    };
    assert_eq!(
        row_groups(&app.projects),
        groups_from_sort,
        "the drawn sections and the sorted rows disagree about machine order"
    );
}

#[test]
fn a_paused_row_counts_as_idle_not_as_running() {
    // Found by rendering the sectioned list: a session paused mid-`working` kept the green
    // `●` and was tallied under `● N running`, so the header claimed a process pause had
    // killed. The row's own label already said `paused`, which is what made the glyph a
    // visible contradiction rather than a subtle one.
    let mut v = view("stopped", Posture::Working, vec![]);
    v.mode = Mode::AgentLoop;
    v.tier = Some(Tier::Autopilot);
    assert_eq!(
        status_category(&v),
        1,
        "precondition: running while enabled"
    );
    v.enabled = false;
    assert_eq!(status_category(&v), 2, "a paused row is idle, not running");

    // And the same for the loudest counter: a paused row does not ask to be acted on.
    let mut needy = view(
        "stopped",
        Posture::NeedsYou,
        vec![stop("s1", "x", RiskClass::Low)],
    );
    needy.mode = Mode::AgentLoop;
    needy.enabled = false;
    assert_eq!(status_category(&needy), 2);
    // The row still says it is PAUSED (rather than reporting the posture of a process that is
    // not running); the stop it holds is spelled out in the preview, not shouted on the row.
    assert!(
        project_row_text(&needy).contains("paused"),
        "{}",
        project_row_text(&needy)
    );
}

#[test]
fn the_chat_chip_survives_beside_a_hard_stop() {
    // 44 columns is the real-tmux suite's own item width, and `NeedsYou` + a live chat is not
    // exotic — it is a human opening a chat to deal with the escalation. The fixed status field
    // and the admitted human chip must both survive at this width.
    let mut v = view(
        "x",
        Posture::NeedsYou,
        vec![stop("s1", "publish", RiskClass::Hard)],
    );
    v.human_attached = true;
    v.last_activity = Some(0);
    let tight = project_row_detail_text_at(&v, 44, 0, ROW_TEST_NOW);
    assert!(tight.contains("user"), "the chip was evicted: {tight:?}");
    assert!(
        tight.contains("needs you"),
        "the label must survive at 44 columns: {tight:?}"
    );
    // …and the row still fits the pane it was given.
    assert!(project_row_line(&v, 44, 0).width() <= 44);
    let line = project_row_detail(&v, 44, 0, ROW_TEST_NOW);
    let attached = line
        .spans
        .iter()
        .find(|span| span.content == " user")
        .expect("human-attached signal");
    assert_eq!(attached.style.fg, Some(agent_manager::theme::accent()));
    assert!(attached.style.add_modifier.contains(Modifier::BOLD));
    // Roomier: unchanged.
    let wide = project_row_detail_text_at(&v, 60, 0, ROW_TEST_NOW);
    assert!(
        wide.contains("user") && wide.contains("needs you"),
        "{wide:?}"
    );
}

#[test]
fn a_disabled_attention_row_recedes_as_paused() {
    let mut v = view("x", Posture::NeedsYou, vec![]);
    v.enabled = false;
    let line = project_row_detail(&v, 80, 0, ROW_TEST_NOW);
    let label = line
        .spans
        .iter()
        .find(|s| s.content.contains("paused"))
        .expect("no label span");
    // The receding label wears the theme's DIM role. It used to have no `fg` at all — the terminal's
    // own foreground plus `DIM` — which a theme cannot express: "quieter than body text" is a colour
    // the theme author chose, not an attribute the terminal picks.
    assert_eq!(label.style.fg, Some(agent_manager::theme::dim()));
    assert!(label.style.add_modifier.contains(Modifier::DIM));
    assert!(!label.style.add_modifier.contains(Modifier::REVERSED));
}

#[test]
fn a_hard_stop_paints_the_row_red_even_when_the_agent_declared_it_low() {
    // `publish` is forced Hard by `policy::effective_risk` whatever risk the agent asked for.
    let v = view(
        "x",
        Posture::NeedsYou,
        vec![stop("s1", "publish", RiskClass::Low)],
    );
    assert_eq!(attention::level(&v), attention::Level::Hard);
    let label = project_row_detail(&v, 80, 0, ROW_TEST_NOW)
        .spans
        .into_iter()
        .find(|s| s.content.contains("needs you"))
        .expect("the label span");
    assert_eq!(
        label.style.fg,
        Some(agent_manager::theme::hard()),
        "a forced-Hard row is red"
    );
    assert!(
        label.style.add_modifier.contains(Modifier::BOLD)
            && !label.style.add_modifier.contains(Modifier::REVERSED),
        "hard state should be strong text without a filled banner"
    );
}

#[test]
fn disabled_project_is_marked() {
    let mut v = view("x", Posture::Working, vec![]);
    v.enabled = false;
    // "paused" is the word (it read "(disabled)" while `enabled:false` was programmatic-only,
    // and `p`/`Enter` are why it changed), and the LABEL field is where it has to appear: it is
    // inside `ROW_FIXED_W`, so it survives the narrow widths where a trailing badge is not
    // drawn at all. Asserted at the real-tmux suite's own content width, which is what caught
    // the trailing version.
    assert!(project_row_detail_text_at(&v, 39, 0, ROW_TEST_NOW).contains("paused"));
    // …and it replaces the posture rather than sitting next to it: a paused row has no agent,
    // so "working" would be a claim about a process that is not running.
    assert!(!project_row_text(&v).contains("working"));
}

/// A disabled row the spawn broker still owes its one launch, as refresh marks it.
fn staged_view(id: &str) -> ProjectView {
    let mut v = agent_loop_view(id);
    v.enabled = false;
    v.spawn_staged = true;
    v.spawned_by = Some("parent".into());
    v.spawned_by_label = Some("parent".into());
    v
}

#[test]
fn a_staged_row_reads_starting_in_rows_and_board() {
    let staged = staged_view("kid");
    let row = project_row_text(&staged);
    assert!(row.contains(" starting… "), "{row}");
    assert!(!row.contains("paused"), "{row}");
    assert_eq!(
        row_group(&staged),
        None,
        "it is on this machine like any other row; `starting…` is what marks it"
    );
    assert_eq!(board_card_cue(&staged, ROW_TEST_NOW).0, "STARTING…");

    // An ordinary pause keeps its word on both surfaces.
    let mut paused = agent_loop_view("held");
    paused.enabled = false;
    assert!(project_row_text(&paused).contains(" paused "));
    assert_eq!(board_card_cue(&paused, ROW_TEST_NOW).0, "PAUSED");

    let mut app = app_with(vec![staged], UiMode::Board);
    let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("STARTING…"), "{screen}");
    assert_eq!(
        screen.matches("PAUSED").count(),
        1,
        "only the lane title says PAUSED: {screen}"
    );

    app.mode = UiMode::Normal;
    let rows = session_rows(&app, 100, 20);
    let at = rows
        .iter()
        .position(|row| row.contains("kid"))
        .unwrap_or_else(|| panic!("{rows:#?}"));
    assert!(rows[at + 1].contains("starting…"), "{rows:#?}");
}

#[test]
fn refresh_marks_a_staged_spawn_row_and_never_as_an_incomplete_fork() {
    use agent_manager::registry::{LaunchRecord, LaunchState};

    let dir = tempfile::tempdir().unwrap();
    let (registry, _root) = reg_with_agent_loop(dir.path(), "kid");
    let staged = |state: LaunchState| {
        Registry::update(&registry, |registry| {
            let row = &mut registry.projects[0];
            row.enabled = false;
            row.spawned_by = Some("parent".into());
            // A hand-edited registry could carry fork lineage too; staging still wins.
            row.forked_from = Some("parent".into());
            row.launch = Some(LaunchRecord {
                server: None,
                request_id: "550e8400-e29b-41d4-a716-446655440000".into(),
                args_hash: "hash".into(),
                state,
                outcome: None,
                kind: agent_manager::registry::LaunchKind::Chat,
                branch: None,
                base_commit: None,
                land_target: None,
                socket: None,
            });
        })
        .unwrap();
        let mut app = app_with(Vec::new(), UiMode::Normal);
        app.registry_path = registry.clone();
        app.refresh();
        app.projects.remove(0)
    };

    let view = staged(LaunchState::Pending);
    assert!(view.spawn_staged && !view.incomplete_fork, "{view:?}");
    let row = project_row_text(&view);
    assert!(row.contains("starting…"), "{row}");

    let view = staged(LaunchState::Started);
    assert!(!view.spawn_staged, "a started launch is an ordinary row");
    assert!(project_row_text(&view).contains("paused"));
}

#[test]
fn session_row_head_width_is_unchanged_for_spawned_rows() {
    // Up to ~125 terminal columns the list pane sits at its 44-column floor, which leaves the
    // row exactly its fixed head. Lineage has no slot there, and `starting…` fits the status
    // field `paused` fills.
    let content_w = sessions_width(100).saturating_sub(8);
    assert_eq!(content_w, 36, "the 44-column sidebar's inner width");

    let mut plain = agent_loop_view("child");
    plain.session_live = true;
    let mut spawned = plain.clone();
    spawned.spawned_by = Some("parent-with-a-very-long-session-id".into());
    spawned.spawned_by_label = Some("發布協調工作流程 parent label that is far too long".into());
    assert_eq!(
        project_row_line(&spawned, content_w, 0),
        project_row_line(&plain, content_w, 0),
        "spawn lineage must not change the Session row"
    );

    let mut paused = agent_loop_view("child");
    paused.enabled = false;
    for v in [&spawned, &staged_view("child"), &paused] {
        let row = project_row_line(v, content_w, 0);
        assert_eq!(row.width(), usize::from(content_w), "{row:?}");
    }

    let app = app_with(vec![spawned, staged_view("kid")], UiMode::Normal);
    let rows = session_rows(&app, 100, 20);
    let at = |needle: &str| {
        rows.iter()
            .position(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing: {rows:#?}"))
    };
    let (child, kid) = (at("child"), at("kid"));
    assert!(!rows.iter().any(|row| row.contains("parent")), "{rows:#?}");
    // The mode tag is on each row's STATE line, and a staged row's reads `starting…` where a
    // paused one reads `paused` — neither costs the identity line a column.
    assert!(rows[child + 1].contains("[S]"), "{:?}", rows[child + 1]);
    assert!(rows[kid + 1].contains("[S]"), "{:?}", rows[kid + 1]);
    // Built rather than scraped: `session_rows` trims each line, which removes exactly the name
    // padding that makes two identity lines the same width.
    assert_eq!(
        project_row_line(&app.projects[0], content_w, 0).width(),
        project_row_line(&app.projects[1], content_w, 0).width(),
        "the IDENTITY lines must be the same width whatever lineage a row carries: {rows:#?}"
    );
}

/// A lineage fixture in ONE group: `api-migration` roots a tree, `release-prep` stands alone.
///
/// `row_order` sorts these by label inside a group, so the sorted order is api-migration, codegen,
/// docs-pass, release-prep, schema-split — deliberately interleaved, so an arrangement that merely
/// preserved the sort would fail every assertion below.
fn lineage_views() -> Vec<ProjectView> {
    let child = |id: &str, parent: Option<&str>| {
        let mut v = view(id, Posture::Working, vec![]);
        v.mode = Mode::AgentLoop;
        v.tier = Some(Tier::Autopilot);
        v.session_live = true;
        v.spawned_by = parent.map(str::to_string);
        v
    };
    let mut views = vec![
        child("api-migration", None),
        child("schema-split", Some("api-migration")),
        child("codegen", Some("schema-split")),
        child("docs-pass", Some("api-migration")),
        child("release-prep", None),
    ];
    views.sort_by(row_order);
    views
}

fn ids(views: &[ProjectView]) -> Vec<&str> {
    views.iter().map(|v| v.id.as_str()).collect()
}

/// EACH CHILD DIRECTLY AFTER ITS OWN PARENT, depth first, and a root's own place is the one the
/// sort gave it. This is the order `j`/`k` walks, so it is also the order the list draws.
#[test]
fn the_tree_reads_as_the_work_was_structured() {
    let mut views = lineage_views();
    assert_eq!(
        ids(&views),
        [
            "api-migration",
            "codegen",
            "docs-pass",
            "release-prep",
            "schema-split"
        ],
        "the sort alone interleaves the tree"
    );

    arrange_lineage(&mut views);

    assert_eq!(
        ids(&views),
        [
            "api-migration",
            "docs-pass",
            "schema-split",
            "codegen",
            "release-prep"
        ],
        "a parent is followed by its descendants, each in the order the sort gave them"
    );
    let members: Vec<usize> = (0..views.len()).collect();
    assert_eq!(
        views
            .iter()
            .enumerate()
            .map(|(i, _)| row_depth(&views, &members, i))
            .collect::<Vec<_>>(),
        [0, 1, 1, 2, 0],
        "and the drawn depth is the distance to its root"
    );
}

/// LINEAGE NOW ALWAYS HOLDS, because a section is a MACHINE and a spawn happens on its parent's
/// machine — so a child and its parent are never in different sections. That is the point of
/// grouping this way: urgency used to split them, and a needy child was drawn flush at the top of
/// `NEEDS YOU` with `from <parent>` in the preview head as the only cue.
#[test]
fn a_child_is_indented_under_its_parent_in_its_machines_section() {
    let mut parent = view("api-migration", Posture::Working, vec![]);
    parent.mode = Mode::AgentLoop;
    parent.tier = Some(Tier::Autopilot);
    parent.session_live = true;
    parent.last_activity = Some(1_000); // older, so only lineage can put it above the child
    let mut needy = view(
        "docs-pass",
        Posture::NeedsYou,
        vec![stop("s1", "publish", RiskClass::Hard)],
    );
    needy.mode = Mode::AgentLoop;
    needy.tier = Some(Tier::Autopilot);
    needy.session_live = true;
    needy.last_activity = Some(9_000);
    needy.spawned_by = Some("api-migration".into());

    let mut views = vec![parent, needy];
    views.sort_by(row_order);
    // By activity alone the child sorts FIRST; lineage is what pulls it back under its parent.
    assert_eq!(ids(&views), ["docs-pass", "api-migration"]);
    arrange_lineage(&mut views);
    assert_eq!(ids(&views), ["api-migration", "docs-pass"]);
    assert_eq!(row_depth(&views, &[0, 1], 1), 1, "the child is one deep");

    let app = App {
        projects: views,
        ..app_with(Vec::new(), UiMode::Normal)
    };
    let rows = session_rows(&app, 100, 20);
    let drawn = rows
        .iter()
        .find(|row| row.contains("docs-pass"))
        .unwrap_or_else(|| panic!("the child was not drawn: {rows:?}"));
    assert!(
        drawn.contains('\u{2514}'),
        "the child must wear its tie: {drawn:?}"
    );
}

/// AN ANCESTOR ON ANOTHER MACHINE DOES NOT INDENT A ROW. A spawn cannot produce this, but the
/// registry can express it, and a row folded under a parent that is not on the screen above it is
/// a row drawn as a child of nothing.
#[test]
fn a_parent_on_another_machine_leaves_the_child_flush() {
    let mut parent = view("api-migration", Posture::Working, vec![]);
    parent.session_live = true;
    let mut child = view("docs-pass", Posture::Working, vec![]);
    child.host = Some("devbox".into());
    child.spawned_by = Some("api-migration".into());

    let mut views = vec![parent, child];
    views.sort_by(row_order);
    arrange_lineage(&mut views);
    assert_eq!(ids(&views), ["api-migration", "docs-pass"]);

    let app = App {
        projects: views,
        ..app_with(Vec::new(), UiMode::Normal)
    };
    let rows = session_rows(&app, 100, 20);
    let drawn = rows
        .iter()
        .find(|row| row.contains("docs-pass"))
        .unwrap_or_else(|| panic!("the child was not drawn: {rows:?}"));
    assert!(
        !drawn.contains('\u{2514}'),
        "it must be drawn flush, with no tie: {drawn:?}"
    );
}

/// THE INDENT IS PAID OUT OF THE NAME FIELD. `ROW_FIXED_W` is what every trailing item is admitted
/// against, and that admission has shipped two regressions of its own — a badge no human could see,
/// and a row that kept the age while dropping the chip saying why nothing was advancing. A tie that
/// widened the head would move all of those thresholds at once.
#[test]
fn the_tie_costs_name_columns_and_never_row_columns() {
    let mut v = view("a-very-long-session-name", Posture::Working, vec![]);
    v.mode = Mode::AgentLoop;
    v.tier = Some(Tier::Autopilot);
    v.session_live = true;

    let flush = project_row_line(&v, 39, 0);
    for depth in 1..=ROW_MAX_INDENT {
        let tied = project_row_line(&v, 39, depth);
        assert_eq!(
            tied.width(),
            flush.width(),
            "depth {depth} changed the row's width"
        );
        let text: String = tied.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            text.starts_with(&format!(
                "{}\u{2514} ",
                " ".repeat((depth - 1) * ROW_INDENT_W)
            )),
            "the tie leads the row at depth {depth}: {text:?}"
        );
        // The tag lives on the STATE line, which carries the same indent so the two lines stay
        // one block.
        let detail = project_row_detail_text_at(&v, 39, depth, ROW_TEST_NOW);
        assert!(detail.contains("[A]"), "{detail:?}");
        assert!(
            detail.starts_with(&" ".repeat(ROW_DETAIL_INDENT as usize + depth * ROW_INDENT_W)),
            "the state line hangs under the name at depth {depth}: {detail:?}"
        );
    }

    // Deeper than the cap draws the cap, rather than eating more of the name.
    let capped: String = project_row_line(&v, ROW_FIXED_W, 9)
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
    let at_cap: String = project_row_line(&v, ROW_FIXED_W, ROW_MAX_INDENT)
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
    assert_eq!(capped, at_cap);
}

/// DEFENSIVE, and cheap. Lineage cannot point in a circle today — a child names a row that already
/// existed — but an arrangement that dropped or repeated a row would silently desync `j`/`k` from
/// the screen, so the pass is written to place every row exactly once whatever the data says.
#[test]
fn a_lineage_that_points_in_a_circle_still_places_every_row_once() {
    let mut a = view("a", Posture::Working, vec![]);
    a.mode = Mode::AgentLoop;
    a.tier = Some(Tier::Autopilot);
    a.session_live = true;
    a.spawned_by = Some("b".into());
    let mut b = view("b", Posture::Working, vec![]);
    b.mode = Mode::AgentLoop;
    b.tier = Some(Tier::Autopilot);
    b.session_live = true;
    b.spawned_by = Some("a".into());

    let mut views = vec![a, b];
    arrange_lineage(&mut views);

    let mut drawn = ids(&views);
    drawn.sort_unstable();
    assert_eq!(drawn, ["a", "b"], "every row, exactly once");
}

/// THE MACHINE IS NAMED WHERE IT IS NOT REDUNDANT, and that is three places: the section header,
/// the preview head of the selected row, and any overlay that acts on the session. NOT on the row
/// itself — its section already says it, and on the real fleet a 27-column chip repeated on ten
/// rows left no columns for the engine or the cadence.
#[test]
fn a_remote_rows_machine_is_named_by_its_section_and_preview_not_by_the_row() {
    let mut v = view("prototypes", Posture::Working, vec![]);
    v.host = Some("me@dev-dsk-me-1a-0b1c2d3e.us-west-2.example.com".into());
    v.engine = Some(Engine::Claude);
    v.last_activity = Some(1_000_000);
    let now = 1_000_000 + 2 * 3_600;

    // THE ROW: no machine, and the columns it used to spend go to the engine and the age.
    let detail = project_row_detail_text_at(&v, 36, 0, now);
    assert!(
        !detail.contains('@'),
        "the row repeats its section's machine: {detail}"
    );
    assert!(
        detail.contains("claude") && detail.contains("2h"),
        "the reclaimed columns did not reach the engine and the age: {detail}"
    );

    // THE SECTION HEADER, and the whole frame, so the preview is drawn too.
    let app = app_with(vec![v], UiMode::Normal);
    let mut terminal = Terminal::new(TestBackend::new(120, 24)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(
        screen.contains("@dev-dsk-me-1a-0b1c2d3e (1)"),
        "the section header does not name the machine: {screen}"
    );
    // THE PREVIEW HEAD, which is what answers "which machine is this row" once a long section has
    // been scrolled past its own header.
    assert_eq!(
        screen.matches("@dev-dsk-me-1a-0b1c2d3e").count(),
        2,
        "the preview head does not name the machine beside the header: {screen}"
    );
    // And neither spells the login or the domain.
    assert!(!screen.contains("me@dev"), "{screen}");
    assert!(!screen.contains("amazon.com"), "{screen}");
}

/// A LABEL A HUMAN CHOSE IS LEFT ALONE while it fits — shortening is for the ssh target nobody
/// picked, not for a name somebody typed. `box.invalid` would otherwise come out as `box`.
#[test]
fn a_configured_host_label_is_not_shortened_when_it_fits() {
    assert_eq!(host_chip("box.invalid", 40), " @box.invalid");
    assert_eq!(host_chip("devbox", 40), " @devbox");
    // Only when it cannot fit does the ladder descend, and the last rung truncates rather than
    // leaving the row silent about its machine.
    assert_eq!(host_chip("me@box.invalid", 12), " @box");
}

/// WHAT THE CHIP REFUSES TO SAY. Each of these came out of the review: a chip that claims a
/// machine and names none is worse than the age it displaced, and a wrong name is worse still.
#[test]
fn the_host_chip_says_nothing_rather_than_something_wrong() {
    // TOO NARROW TO NAME ANYTHING: empty, so the row's budget is untouched and the age survives.
    // The first cut returned `truncate(.., w.max(1))` here — a bare `…` that spent the age's
    // reserved column to claim a host it could not name.
    assert_eq!(host_chip("me@box.invalid", 4), "");
    assert_eq!(host_chip("me@box.invalid", 0), "");

    // AN IPv4 LITERAL IS NOT DOT-SEPARATED NAMING: `10.0.0.5` shortened to `10` would name a
    // different machine. It keeps the whole address, or says nothing.
    // At 20 the WHOLE label fits and the top rung wins, `user@` and all — that is the ladder.
    assert_eq!(host_chip("user@10.0.0.5", 20), " @user@10.0.0.5");
    // At 12 it descends, and the address stays whole rather than shortening to `10`.
    assert_eq!(host_chip("user@10.0.0.5", 12), " @10.0.0.5");
    // Too narrow to name five characters of it, so nothing at all: see `HOST_CHIP_MIN`.
    assert_eq!(host_chip("10.0.0.5", 6), "");
    // Given the floor it keeps the TAIL under an ellipsis — the distinguishing end of an address,
    // exactly as for a hostname. What it never does is silently drop octets to `@10`.
    assert_eq!(host_chip("10.0.0.5", 8), " @\u{2026}0.0.5");
    // A hostname that merely begins with digits still shortens.
    assert_eq!(host_chip("2b-box.corp.invalid", 10), " @2b-box");

    // A LABEL THAT NAMES NOTHING gets no chip at all, rather than a bare `@`. `hosts` in
    // `pmtui.json` is hand-edited, so `{"ssh": ""}` is reachable.
    assert_eq!(host_chip("", 40), "");
    assert_eq!(host_chip("me@", 40), "");

    // THE LAST RUNG KEEPS THE TAIL: a fleet shares its prefix and differs in the final segment,
    // so cutting the end would name the one thing every box has in common.
    let narrow = host_chip("me@dev-dsk-me-1a-0b1c2d3e.us-west-2.example.com", 12);
    assert!(
        narrow.ends_with("0b1c2d3e"),
        "the distinguishing tail was cut: {narrow}"
    );
}

/// THE AGE SURVIVES AT THE NARROWEST WIDTH THE DASHBOARD RUNS AT. The chip's budget reserves the
/// age column, but the first cut then spent it anyway: the ladder's last rung was
/// `truncate(.., w.max(1))`, which returns a one-column `…` even when the reserve was zero. Found
/// by review at a 24-column terminal, where the state line gets 18 columns and exactly 4 are left
/// after `paused [S]` — so the age was replaced by an ellipsis naming nothing.
#[test]
fn a_chip_that_cannot_name_a_machine_does_not_spend_the_ages_column() {
    let mut v = view("alpha", Posture::Working, vec![]);
    v.host = Some("me@dev-dsk-me-1a-0b1c2d3e.us-west-2.example.com".into());
    v.session_live = true;
    v.last_activity = Some(1_000_000);
    let now = 1_000_000 + 2 * 3_600;

    // CALIBRATED AGAINST THE LOCAL ROW rather than against a width I picked: wherever a local row
    // of the same shape can show its age, the remote one must too. Adding a host must never be
    // what costs the age.
    let mut local = v.clone();
    local.host = None;
    for content_w in 8u16..=40 {
        let remote = project_row_detail_text_at(&v, content_w, 0, now);
        if !project_row_detail_text_at(&local, content_w, 0, now).contains("2h") {
            continue; // the line is too narrow for an age at all, host or no host
        }
        assert!(
            remote.contains("2h"),
            "the age was spent on the host chip at {content_w} columns: {remote:?}"
        );
        // And whatever columns the chip did take, it named a machine with them.
        if remote.contains(" @") {
            assert!(
                remote.contains("dcce8"),
                "a chip was drawn that names no machine at {content_w} columns: {remote:?}"
            );
        }
    }
}

/// THE HEADER FITS ITS LINE AND STILL NAMES BOTH THINGS, at every width and count. There was no
/// direct test of this function, and review found two failures that only arithmetic shows: the
/// `THIS MACHINE` arm ignored the budget entirely, so at `MIN_W` (24) ratatui clipped the needy
/// count off the one section every user has; and the host arm went through `host_chip`, which
/// returns EMPTY below its floor, so a narrow remote section read `" (3)"` and named no machine.
/// The narrowest header that can carry a machine name, a row count AND a needy count whole.
const HEADER_FITS_BOTH: usize = 24;

#[test]
fn a_section_header_fits_its_width_and_never_sheds_the_needy_count() {
    let host = "me@dev-dsk-me-1a-0b1c2d3e.us-west-2.example.com";
    for w in 6u16..=60 {
        for n in [1usize, 9, 10, 100] {
            for needy in [0usize, 1, 10] {
                for group in [None, Some(host), Some("devbox"), Some("10.0.0.5")] {
                    let line = group_header(group, n, needy, w);
                    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                    assert!(
                        text_cols(&text) <= usize::from(w),
                        "{group:?} n={n} needy={needy} w={w} overflows: {text:?}"
                    );
                    // THE COUNT IS WHAT STAYS. It is the only accounting of needy sessions in the
                    // list now, so it survives every width that can hold it at all.
                    if needy > 0 && usize::from(w) >= HEADER_FITS_BOTH {
                        assert!(
                            text.contains(&format!("{needy} need you")),
                            "{group:?} n={n} w={w} shed the needy count: {text:?}"
                        );
                    }
                    // AND WHEREVER THE LINE CAN HOLD BOTH, both survive. A header is given
                    // `area.width - 8`, so the tightest supported terminal leaves it only sixteen
                    // columns — less than `\u{b7} 10 need you` alone — and there the backstop
                    // truncates. The width-proof accounting is the STATUS BAR's own fleet-wide
                    // `\u{25d0} N need you`, which degrades to a glyph and a number.
                    if usize::from(w) >= HEADER_FITS_BOTH {
                        assert!(
                            text.contains(&format!("({n})")),
                            "{group:?} w={w} lost its count of rows: {text:?}"
                        );
                        // Something of the name survives, rather than the arm collapsing to a
                        // bare `" (3)"` the way the `host_chip` floor used to make it.
                        match group {
                            None => assert!(
                                text.starts_with('T'),
                                "w={w} lost this machine's name: {text:?}"
                            ),
                            Some(_) => assert!(
                                text.starts_with('@') && !text.starts_with("@ "),
                                "{group:?} w={w} named no machine: {text:?}"
                            ),
                        }
                    }
                }
            }
        }
    }

    // The real fleet's shape, at the real header width: both survive whole.
    let line = group_header(Some(host), 10, 2, 42);
    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(
        text.contains("(10)") && text.contains("2 need you"),
        "{text:?}"
    );
}

/// A PAUSED ROW DOES NOT WANT A HUMAN, whatever posture it froze on. Found by rendering the merged
/// list against a real fleet: a paused session whose last posture was `needs you` sorted to the TOP
/// of its machine and was counted on its header, above a live session that had moved more recently.
/// `display::status_category` has always kept such a row out of the status bar's needy chip, so the
/// header had been claiming two when one.
#[test]
fn a_paused_row_is_not_counted_or_sorted_as_needing_a_human() {
    let mut frozen = view("was-asking", Posture::NeedsYou, vec![]);
    frozen.enabled = false;
    frozen.last_activity = Some(1_000); // long idle, so only the bad key could lift it
    let mut live = view("moved-recently", Posture::Working, vec![]);
    live.session_live = true;
    live.last_activity = Some(9_000);

    assert!(!row_wants_you(&frozen), "a paused row wants nothing");
    assert!(row_wants_you(&view_needy()), "a live needy row does");

    let mut views = vec![frozen, live];
    views.sort_by(row_order);
    assert_eq!(
        ids(&views),
        ["moved-recently", "was-asking"],
        "a paused row must not be lifted above a live one by its frozen posture"
    );

    // AND THE HEADER DOES NOT COUNT IT, so it cannot disagree with the status bar.
    let app = app_with(views, UiMode::Normal);
    let rows = session_rows(&app, 100, 24);
    assert!(
        rows.iter().any(|r| r.contains("THIS MACHINE (2)")),
        "{rows:#?}"
    );
    assert!(
        !rows.iter().any(|r| r.contains("need you")),
        "the header counted a paused row as needing a human: {rows:#?}"
    );
}

/// A live row that really is waiting, for the assertion above to lean on.
fn view_needy() -> ProjectView {
    let mut v = view("asking", Posture::NeedsYou, vec![]);
    v.session_live = true;
    v
}

/// A PAUSED ROW SINKS BELOW THE LIVE ONES inside its machine. Activity alone put a session paused a
/// week ago above a live one that last moved a month ago, which reads as a ranking of attention
/// while `paused` means nothing is going to move it again. Seen on a real fleet; the human was
/// asked, because it is a second deviation from "order by last active".
#[test]
fn a_paused_row_sorts_below_the_live_ones_in_its_machine() {
    // AND NOT LIFTED BACK UP BY A FROZEN QUESTION. This guards KEY 1's own `enabled` conjunct, not
    // the choice of key 2: change key 1 to a raw `posture.needs_attention()` and `paused-asking`
    // goes first. The first version of this comment credited key 2, which cannot be it —
    // `row_wants_you` there would duplicate key 1. See `docs/decisions.md`.
    let mut paused_asking = view("paused-asking", Posture::NeedsYou, vec![]);
    paused_asking.enabled = false;
    paused_asking.last_activity = Some(9_000);
    let mut live = view("live", Posture::Working, vec![]);
    live.session_live = true;
    live.last_activity = Some(1_000);
    let mut views = vec![paused_asking, live];
    views.sort_by(row_order);
    assert_eq!(
        ids(&views),
        ["live", "paused-asking"],
        "a pause stays authoritative"
    );

    // Among the live ones, activity still decides; among the paused ones too.
    let mut newer = view("newer", Posture::Working, vec![]);
    newer.session_live = true;
    newer.last_activity = Some(5_000);
    let mut older = view("older", Posture::Working, vec![]);
    older.session_live = true;
    older.last_activity = Some(2_000);
    let mut held_new = view("held-new", Posture::Working, vec![]);
    held_new.enabled = false;
    held_new.last_activity = Some(8_000);
    let mut held_old = view("held-old", Posture::Working, vec![]);
    held_old.enabled = false;
    held_old.last_activity = Some(1_000);
    let mut views = vec![held_old, newer, held_new, older];
    views.sort_by(row_order);
    assert_eq!(ids(&views), ["newer", "older", "held-new", "held-old"]);
}

/// A PAUSED PARENT DRAGS ITS WHOLE SUBTREE DOWN, INCLUDING A NEEDY CHILD. Pinned because it is a
/// REGRESSION this ordering introduced, not a property anybody chose: `push_descendants` emits a
/// root's children immediately after it with no tier test, so the sink key does not place a row —
/// it places that row's ROOT, and the subtree follows.
///
/// Measured both ways in this repo. With the key, a needy child of a paused parent is drawn LAST in
/// its machine; without it, second. `docs/decisions.md` calls the attention key "the whole
/// implementation" of "a row a human must act on is never one they must go looking for", and a
/// pause on the parent defeats it — reachable today by pausing a coordinator whose children still
/// run, because a pause does not cascade.
///
/// CHOSEN, not merely tolerated. Asked and answered: "a child belongs with its parent, and the
/// status bar still counts the needy one". Ranking a parent by the most urgent session in its
/// subtree was offered and declined, so lineage is the stronger rule and these tiers describe
/// ROOTS. This test is the record of that, so the next reader meets it deliberately.
#[test]
fn a_paused_parent_drags_its_needy_child_to_the_bottom() {
    let mut root = view("a-live-root", Posture::Working, vec![]);
    root.session_live = true;
    root.last_activity = Some(5_000);
    let mut parent = view("p-paused-parent", Posture::Working, vec![]);
    parent.enabled = false;
    parent.last_activity = Some(9_000);
    let mut child = view("c-needy-child", Posture::NeedsYou, vec![]);
    child.session_live = true;
    child.last_activity = Some(100);
    child.spawned_by = Some("p-paused-parent".into());

    let mut views = vec![root, parent, child];
    views.sort_by(row_order);
    arrange_lineage(&mut views);
    assert_eq!(
        ids(&views),
        ["a-live-root", "p-paused-parent", "c-needy-child"],
        "lineage keeps the child with its parent, so the paused tier takes it too"
    );

    // AND A PAUSED CHILD RIDES UP with a live parent, which is the mirror of the same rule — so the
    // three tiers describe ROOTS, not every row.
    let mut parent = view("a-live-parent", Posture::Working, vec![]);
    parent.session_live = true;
    parent.last_activity = Some(9_000);
    let mut held = view("b-paused-child", Posture::Working, vec![]);
    held.enabled = false;
    held.last_activity = Some(50);
    held.spawned_by = Some("a-live-parent".into());
    let mut other = view("c-live-root", Posture::Working, vec![]);
    other.session_live = true;
    other.last_activity = Some(3_000);

    let mut views = vec![parent, held, other];
    views.sort_by(row_order);
    arrange_lineage(&mut views);
    assert_eq!(
        ids(&views),
        ["a-live-parent", "b-paused-child", "c-live-root"],
        "a paused row IS drawn above a running one when lineage puts it there"
    );
}

// ---- the age column's source: the pane first, the ledger second ------------------------

/// A SESSION pmd HAS NEVER DRIVEN STILL HAS AN AGE.
///
/// `read_agent_loop` takes `last_activity` from the ledger's `updated_at`, which only pmd writes,
/// so a row with no `state.json` had none at all and the column read `—` beside a terminal that
/// moved seconds ago. Measured on a real fleet: six rows, two of them enabled with live tmux
/// sessions. tmux has known this all along as `#{session_activity}`.
/// → `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".
#[test]
fn a_row_with_no_ledger_takes_its_age_from_the_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let session = agent_manager::tmux::session_name("bot", &root);
    let mut app = app_with(vec![], UiMode::Normal);
    app.registry_path = reg_path.clone();
    app.agent_tmux = Box::new(crate::tests::FakePane::default().active_at(&session, 4_242));

    app.refresh();

    assert_eq!(
        app.projects[0].last_activity,
        Some(4_242),
        "no ledger exists, so the terminal's own activity is the only answer"
    );
}

/// THE NEWER OF THE TWO WINS. The ledger is pmd's heartbeat and the pane is the terminal's own
/// activity; neither is always the later one, and a row's age must be the last time ANYTHING
/// happened rather than whichever source the code looked at first.
#[test]
fn a_rows_age_is_the_newer_of_the_ledger_and_the_terminal() {
    for (ledger_at, pane_at, want) in [(1_000, 9_000, 9_000), (9_000, 1_000, 9_000)] {
        let dir = tempfile::tempdir().unwrap();
        let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
        let paths = ProjectPaths::for_session(&root, "bot");
        let ledger = job::AgentLoopState::fresh(Engine::Claude, Some(300), ledger_at);
        job::save(&paths, &ledger).unwrap();
        let session = agent_manager::tmux::session_name("bot", &root);
        let mut app = app_with(vec![], UiMode::Normal);
        app.registry_path = reg_path.clone();
        app.agent_tmux = Box::new(crate::tests::FakePane::default().active_at(&session, pane_at));

        app.refresh();

        assert_eq!(
            app.projects[0].last_activity,
            Some(want),
            "ledger {ledger_at} and pane {pane_at} must report {want}"
        );
    }
}

/// A SERVER THAT ANSWERS NOTHING LEAVES THE LEDGER ALONE. An unreachable tmux returns an empty
/// map, and an empty map must read as "no answer" rather than as "no activity" — otherwise a row
/// whose server is gone would lose the history its ledger still holds.
#[test]
fn a_silent_server_does_not_erase_the_ledgers_age() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let paths = ProjectPaths::for_session(&root, "bot");
    job::save(
        &paths,
        &job::AgentLoopState::fresh(Engine::Claude, Some(300), 7_777),
    )
    .unwrap();
    let mut app = app_with(vec![], UiMode::Normal);
    app.registry_path = reg_path.clone();
    app.agent_tmux = Box::new(crate::tests::FakePane::default());

    app.refresh();

    assert_eq!(app.projects[0].last_activity, Some(7_777));
}
