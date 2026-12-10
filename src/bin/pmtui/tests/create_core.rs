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

#[test]
fn a_name_the_list_cannot_hold_is_refused_before_anything_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    let mut s = spec(&dir, Tier::Standard, "");
    s.name = "bad\nname".into();
    let refused = create(&reg, &s, &dir).unwrap_err();
    assert!(
        refused.message().contains("control characters"),
        "{refused:?}"
    );
    assert!(!dir.join(".project-state").exists());
}

/// A Message no launch command can carry is refused HERE, before an id is reserved, because the
/// far CLI has no form to keep open.
#[test]
fn a_message_too_long_to_launch_is_refused_before_anything_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    let huge = "x".repeat(agent_manager::tmux::LAUNCH_COMMAND_MAX_BYTES + 1);
    let refused = create(&reg, &spec(&dir, Tier::Standard, &huge), &dir).unwrap_err();
    assert!(
        refused.message().contains("initial message too long"),
        "{refused:?}"
    );
    assert!(!dir.join(".project-state").exists());
}

/// A folder this user cannot write fails at the SEED, with nothing registered.
#[test]
fn a_folder_that_cannot_be_seeded_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(tmp.path()).unwrap();
    let dir = base.join("ro");
    std::fs::create_dir(&dir).unwrap();
    let reg = base.join("registry.json");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let refused = create(&reg, &spec(&dir, Tier::Standard, ""), &dir);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let refused = refused.unwrap_err();
    assert!(
        refused.message().contains("could not set up the session"),
        "{refused:?}"
    );
    assert!(!reg.exists() || Registry::load(&reg).unwrap().projects.is_empty());
}

/// AN ID TAKEN SINCE THE UNLEASED READ is not pushed twice: the registry may already hold it by
/// the time the lease is ours, and two rows with one id is the bug `RowKey` exists to prevent.
#[test]
fn register_refuses_an_id_already_in_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let reg = dir.join("registry.json");
    let made = create(&reg, &spec(&dir, Tier::Standard, ""), &dir).unwrap();
    let again = Registry::load(&reg).unwrap().projects[0].clone();
    let refused = crate::create_core::register(&reg, again).unwrap_err();
    assert!(refused.is_retryable(), "{refused:?}");
    assert!(refused.message().contains(&made.id), "{refused:?}");
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "never two rows"
    );
}

/// An unwritable registry is the TERMINAL family: retrying cannot help.
#[test]
fn register_on_an_unwritable_registry_is_terminal() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(tmp.path()).unwrap();
    let regdir = base.join("regdir");
    std::fs::create_dir(&regdir).unwrap();
    let reg = regdir.join("registry.json");
    Registry::default().save(&reg).unwrap();
    let made = create(&reg, &spec(&base, Tier::Standard, ""), &base).unwrap();
    let mut entry = Registry::load(&reg).unwrap().projects[0].clone();
    entry.id = format!("{}-other", made.id);
    std::fs::set_permissions(&regdir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let refused = crate::create_core::register(&reg, entry);
    std::fs::set_permissions(&regdir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let refused = refused.unwrap_err();
    assert!(!refused.is_retryable(), "{refused:?}");
    assert!(
        refused
            .message()
            .contains("could not save the session list"),
        "{refused:?}"
    );
}
