//! `p`, Enter-resume, `r`, `d`, `a` and the startup autopilot line name a session by its label.

use super::*;

const ID: &str = "needs-review";
const NAME: &str = "Release Gate";

/// A local row labelled `NAME`, on disk and on screen, with the dial at `tier`.
fn labelled_app(dir: &Path, tier: Tier) -> App {
    let (reg_path, _root) = reg_with_tier(dir, ID, tier);
    Registry::update(&reg_path, |reg| {
        reg.projects[0].display_name = Some(NAME.into());
    })
    .unwrap();
    loop_app(&reg_path)
}

fn assert_named(status: &str) {
    assert!(
        status.contains(NAME) && !status.contains(ID),
        "status must name the label, not the id: {status}"
    );
}

#[test]
fn pause_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Autopilot);
    app.pause_session();
    assert!(app.status.contains("paused"), "{}", app.status);
    assert_named(&app.status);

    app.pause_session();
    assert!(app.status.contains("already paused"), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn remove_names_the_label_it_read_before_the_row_went() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Standard);
    let root = Registry::load(&app.registry_path).unwrap().projects[0]
        .root
        .clone();
    let session = session_name(ID, &root);
    app.remove_project(&(None, ID.into()), &session, None);
    assert!(app.status.starts_with("removed "), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn resume_status_names_a_drawn_row_by_label_and_an_undrawn_one_by_id() {
    use crate::session_ops::{Done, Refusal, Resumed};
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Standard);

    let s = app.resume_status(
        ID,
        Err(Refusal::Terminal(format!("{ID} is still being created"))),
        None,
    );
    assert_eq!(s, format!("{NAME} is still being created"));
    let s = app.resume_status(
        ID,
        Err(Refusal::Terminal("the list is corrupt".into())),
        None,
    );
    assert_named(&s);
    let s = app.resume_status(
        ID,
        Ok(Resumed {
            done: Done::Changed,
            started: None,
            woken: Ok(()),
            already_running: true,
        }),
        None,
    );
    assert!(s.contains("resumed"), "{s}");
    assert_named(&s);

    // A row the registry lost but the screen still draws is named as drawn; one the screen no
    // longer draws keeps its id, because `shown_name` has nothing to match.
    let s = app.resume_status(
        ID,
        Err(Refusal::Terminal(format!("{ID} is gone from the list"))),
        None,
    );
    assert_eq!(s, format!("{NAME} is gone from the list"));
    let s = app.resume_status(
        "never-drawn",
        Err(Refusal::Terminal(
            "never-drawn is gone from the list".into(),
        )),
        None,
    );
    assert_eq!(s, "never-drawn is gone from the list");
}

#[test]
fn apply_on_a_chat_row_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Standard);
    app.begin_apply();
    assert!(app.status.contains("is not a job"), "{}", app.status);
    assert_named(&app.status);
}

#[test]
fn startup_autopilot_line_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Autopilot);
    let _held = hold_current_daemon(&app.registry_path, "pm-test");
    app.status.clear();
    app.ensure_daemon_for_enabled_autopilot();
    assert!(app.status.contains("is on Autopilot"), "{}", app.status);
    assert_named(&app.status);
}

/// A refusal the row alone decides (`f` on an attached row) names it by label. `fork_refusal` builds
/// its wording from the id; the rename happens where it reaches the status line.
#[test]
fn a_fork_refusal_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Standard);
    app.projects[0].human_attached = true;
    app.request_fork(false);
    assert!(app.status.contains("attached"), "{}", app.status);
    assert_named(&app.status);
}

/// `start_refusal` is the shared "this row may not start" check behind `m` and Enter. A job row is
/// the simplest way to reach it.
#[test]
fn a_start_refusal_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Standard);
    Registry::update(&app.registry_path.clone(), |reg| {
        reg.projects[0].launch = Some(agent_manager::registry::LaunchRecord {
            server: None,
            request_id: "550e8400-e29b-41d4-a716-446655440000".into(),
            args_hash: "h".into(),
            state: agent_manager::registry::LaunchState::Started,
            outcome: None,
            kind: agent_manager::registry::LaunchKind::Job,
            branch: None,
            base_commit: None,
            land_target: None,
            socket: None,
        });
    })
    .unwrap();
    let s = app.turn_autopilot_on(ID);
    assert!(s.contains("is a job"), "{s}");
    assert_named(&s);
    let entry = Registry::load(&app.registry_path).unwrap().projects[0].clone();
    assert!(app.refuse_unstartable(&entry));
    assert_named(&app.status);
}

/// `v` on a row with no decisions yet names it by label.
#[test]
fn the_audit_overlay_names_the_label() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = labelled_app(dir.path(), Tier::Autopilot);
    app.open_decisions();
    assert!(
        app.status.contains("no autopilot decisions yet"),
        "{}",
        app.status
    );
    assert_named(&app.status);
}
