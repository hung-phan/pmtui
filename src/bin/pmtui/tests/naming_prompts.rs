//! The prompts, rename, switcher and Enter status lines name a session by its label.

use super::*;

fn labelled(mut v: ProjectView, label: &str) -> ProjectView {
    v.display_name = Some(label.into());
    v
}

/// Holds: the label is there AND the id the screen hides is not.
fn names_by_label(status: &str, label: &str, id: &str) {
    assert!(
        status.contains(label),
        "status must name {label:?}: {status}"
    );
    assert!(
        !status.contains(id),
        "status must not say the id {id:?}: {status}"
    );
}

#[test]
fn the_switcher_names_the_picked_row_and_its_own_machine() {
    // A local namesake with ANOTHER label: picking the far row must name the far row's label.
    let local = labelled(agent_loop_view("needs-review"), "Local Gate");
    let mut far = labelled(agent_loop_view("needs-review"), "Far Gate");
    far.host = Some("devbox".into());
    let mut app = app_with(vec![local, far], UiMode::Normal);
    app.begin_switcher();
    let UiMode::Switching { items, .. } = &app.mode else {
        panic!("the switcher did not open");
    };
    let far_at = items.iter().position(|i| i.host.is_some()).unwrap();
    app.choose_switch_result(far_at);
    names_by_label(&app.status, "Far Gate", "needs-review");
    assert!(!app.status.contains("Local Gate"), "{}", app.status);
}

#[test]
fn a_rename_names_the_row_as_it_was_shown_and_as_it_now_is() {
    let dir = tempfile::tempdir().unwrap();
    let (registry, _root) = reg_with_agent_loop(dir.path(), "bot");
    Registry::update(&registry, |r| {
        r.projects[0].display_name = Some("Old Name".into())
    })
    .unwrap();
    let mut app = loop_app(&registry);
    handle_key(&mut app, KeyCode::Char('R'), KeyModifiers::SHIFT);
    let UiMode::Renaming { input, .. } = &mut app.mode else {
        panic!("rename field did not open");
    };
    *input = Field::from("New Name");
    handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.status, "renamed Old Name to New Name");
}

#[test]
fn enter_names_the_row_it_arms() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    Registry::update(&reg_path, |r| {
        r.projects[0].display_name = Some("Release Gate".into())
    })
    .unwrap();
    let lock = ProjectPaths::for_session(&root, "bot")
        .daemon_dir()
        .join("driver.lock");
    let _held = lease::try_acquire(&lock).unwrap().expect("lease is free");
    let mut app = loop_app(&reg_path);
    app.request_attach();
    assert!(
        app.status.contains("creating on the first wake"),
        "{}",
        app.status
    );
    names_by_label(&app.status, "Release Gate", "bot");
}

#[test]
fn an_answer_refused_with_autopilot_off_names_the_row() {
    let mut v = labelled(agent_loop_view("needs-review"), "Release Gate");
    v.stops = vec![stop("s1", "ambiguity", RiskClass::Medium)];
    let mut app = app_with(vec![v], UiMode::Normal);
    app.begin_answer();
    assert!(app.status.contains("autopilot off"), "{}", app.status);
    names_by_label(&app.status, "Release Gate", "needs-review");
}

#[test]
fn the_goal_and_directive_refusals_on_standard_name_the_row() {
    let mut app = app_with(
        vec![labelled(agent_loop_view("needs-review"), "Release Gate")],
        UiMode::Normal,
    );
    app.begin_goal_edit();
    assert!(
        app.status.contains("the goal steers autopilot"),
        "{}",
        app.status
    );
    names_by_label(&app.status, "Release Gate", "needs-review");
    app.begin_directive_edit();
    assert!(
        app.status.contains("the directive limits"),
        "{}",
        app.status
    );
    names_by_label(&app.status, "Release Gate", "needs-review");
}

#[test]
fn a_goal_and_a_directive_write_name_the_row() {
    let app = app_with(
        vec![labelled(
            autopilot_loop_view("needs-review"),
            "Release Gate",
        )],
        UiMode::Normal,
    );
    let goal = app.goal_edit_status("needs-review", Ok(GoalEdit::Written { lines: 1 }));
    assert!(goal.contains("goal updated"), "{goal}");
    names_by_label(&goal, "Release Gate", "needs-review");
    let directive =
        app.directive_edit_status("needs-review", Ok(DirectiveEdit::Written { lines: 1 }));
    assert!(directive.contains("directive set"), "{directive}");
    names_by_label(&directive, "Release Gate", "needs-review");
}

#[test]
fn a_far_goal_save_names_the_far_row() {
    let (mut app, _dir) = super::remote_gates::remote_app();
    app.projects[0].tier = Some(Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.projects[0].display_name = Some("Far Gate".into());
    app.begin_goal_edit();
    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("ship it");
    }
    app.submit_goal_edit();
    // DISPATCHED: the goal and the dial it may arm are one operation off the render thread, and the
    // receipt arrives through the drain. This fixture runs the job inline.
    app.drain_sent_writes();
    assert!(
        app.status.contains("goal saved on devbox"),
        "{}",
        app.status
    );
    names_by_label(&app.status, "Far Gate", "alpha");
}
