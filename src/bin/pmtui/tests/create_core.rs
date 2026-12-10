//! The one create core behind `n` and `pmtui session --create`.

use crate::create_core::{CreateSpec, create};
use crate::session_ops::Refusal;
use agent_manager::registry::{Engine, Registry};
use agent_manager::state::Tier;

fn spec(dir: &std::path::Path, tier: Tier, goal: &str) -> CreateSpec {
    CreateSpec {
        dir: dir.to_path_buf(),
        name: "Release Gate".into(),
        tier,
        engine: Engine::Claude,
        worker_model: None,
        decider_engine: Engine::Claude,
        decider_model: None,
        goal: goal.into(),
        cadence_s: Some(600),
        task_mode: false,
    }
}

#[test]
fn a_create_registers_one_named_row_with_its_goal_and_cadence() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    let made = create(&reg, &spec(&dir, Tier::Autopilot, "ship it"), &dir).unwrap();
    assert_eq!(made.name, "Release Gate");
    let rows = Registry::load(&reg).unwrap().projects;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, made.id);
    assert_eq!(rows[0].display_name.as_deref(), Some("Release Gate"));
    assert_eq!(rows[0].cadence_s, Some(600));
    assert_eq!(
        rows[0].initial_prompt, None,
        "an Autopilot goal is the brief, not a Message"
    );
    let brief = agent_manager::state::ProjectPaths::for_session(&dir, &made.id).brief();
    assert_eq!(std::fs::read_to_string(brief).unwrap().trim(), "ship it");
}

#[test]
fn a_standard_create_carries_its_message_and_no_cadence() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    let made = create(&reg, &spec(&dir, Tier::Standard, "hello"), &dir).unwrap();
    assert_eq!(made.initial_prompt.as_deref(), Some("hello"));
    let rows = Registry::load(&reg).unwrap().projects;
    assert_eq!(
        rows[0].cadence_s, None,
        "Standard never asked for a heartbeat"
    );
}

#[test]
fn an_autopilot_create_without_a_goal_is_refused_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    let refused = create(&reg, &spec(&dir, Tier::Autopilot, "  "), &dir).unwrap_err();
    assert!(matches!(refused, Refusal::Terminal(_)), "{refused:?}");
    assert!(!reg.exists(), "a refusal must not create the registry");
}

#[test]
fn an_unreadable_registry_is_refused_rather_than_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    std::fs::write(&reg, "{ not json").unwrap();
    let refused = create(&reg, &spec(&dir, Tier::Standard, ""), &dir).unwrap_err();
    assert!(refused.message().contains("not overwriting"), "{refused:?}");
    assert_eq!(std::fs::read_to_string(&reg).unwrap(), "{ not json");
}

/// THE WIRE CONTRACT of `pmtui session --create`: the spec round-trips, and a field this build does
/// not know is REFUSED rather than dropped, so an older far host cannot silently ignore one.
#[test]
fn the_spec_round_trips_and_refuses_an_unknown_field() {
    let s = spec(std::path::Path::new("/srv/proj"), Tier::Autopilot, "goal");
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<CreateSpec>(&json).unwrap(), s);
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v["from_the_future"] = serde_json::json!(true);
    assert!(serde_json::from_value::<CreateSpec>(v).is_err());
}

/// EXIT 3 MEANS NOTHING WAS WRITTEN, and a create seeds its state dir before the registry push. So
/// a contended lease must take that dir back out, or a retry leaves an orphan beside its new id.
#[test]
fn a_contended_registry_is_retryable_and_leaves_no_state_behind() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    Registry::default().save(&reg).unwrap();
    let _held = agent_manager::lease::try_acquire(&agent_manager::lease::write_lock_path(&reg))
        .unwrap()
        .expect("the test holds the write lease");
    let refused = create(&reg, &spec(&dir, Tier::Standard, ""), &dir).unwrap_err();
    assert!(refused.is_retryable(), "{refused:?}");
    let sessions = dir.join(".project-state").join("sessions");
    let left: Vec<_> = std::fs::read_dir(&sessions)
        .map(|it| it.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    assert!(
        left.is_empty(),
        "a refused create left state behind: {left:?}"
    );
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}
