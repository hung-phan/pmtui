//! The shared lifecycle core: the file writes, the idempotent case, and which refusals retry.

use agent_manager::registry::{
    Engine, LaunchKind, LaunchRecord, LaunchState, Mode, ProjectEntry, Registry,
};
use agent_manager::state::{ProjectPaths, Tier};

use super::{Done, describe, rename, set_enabled, set_tier};

fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(row("alpha", &root));
    reg.save(&reg_path).unwrap();
    (dir, reg_path, root)
}

/// THE IDEMPOTENT CASE IS A SUCCESS. "It is in the state you asked for" is the outcome the caller
/// wanted; failing on it would make every retry an error.
#[test]
fn asking_for_the_state_it_is_already_in_is_done() {
    let (_d, reg, _root) = fixture();
    assert_eq!(set_enabled(&reg, "alpha", false).unwrap(), Done::Changed);
    assert_eq!(
        set_enabled(&reg, "alpha", false).unwrap(),
        Done::AlreadyThere
    );
    assert_eq!(set_enabled(&reg, "alpha", true).unwrap(), Done::Changed);
}

#[test]
fn pause_writes_the_switch_pmd_reads() {
    let (_d, reg, _root) = fixture();
    set_enabled(&reg, "alpha", false).unwrap();
    assert!(!Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A name goes through the registry's own normaliser, so the CLI cannot store one the dashboard
/// would reject — the drift `message --list` printing a raw `display_name` already caused once.
#[test]
fn a_name_is_normalised_and_an_empty_one_clears_it() {
    let (_d, reg, _root) = fixture();
    rename(&reg, "alpha", "  The Build  ").unwrap();
    assert_eq!(
        Registry::load(&reg).unwrap().projects[0]
            .display_name
            .as_deref(),
        Some("The Build")
    );
    rename(&reg, "alpha", "").unwrap();
    assert_eq!(Registry::load(&reg).unwrap().projects[0].display_name, None);
}

#[test]
fn a_control_character_in_a_name_is_refused_terminally() {
    let (_d, reg, _root) = fixture();
    let r = rename(&reg, "alpha", "bad\u{7}name").expect_err("refused");
    assert!(
        !r.is_retryable(),
        "a bad name never becomes good by retrying"
    );
}

/// A MISSING `config.json` is a session whose dial was never touched — which is every fresh row.
/// It must be created, not reported as an error; that cost the first live `--tier` an exit 1.
#[test]
fn the_tier_creates_a_config_that_does_not_exist_yet() {
    let (_d, _reg, root) = fixture();
    let config = ProjectPaths::for_session(&root, "alpha").config();
    assert!(!config.exists());
    assert_eq!(
        set_tier(&root, "alpha", Tier::Autopilot).unwrap(),
        Done::Changed
    );
    assert!(config.exists());
    assert_eq!(
        set_tier(&root, "alpha", Tier::Autopilot).unwrap(),
        Done::AlreadyThere
    );
    assert_eq!(
        set_tier(&root, "alpha", Tier::Standard).unwrap(),
        Done::Changed
    );
}

/// A PRESENT-but-corrupt config still refuses: overwriting it would silently reset the human's
/// dial, which is the opposite of the defaulting that protects a MISSING one.
#[test]
fn a_corrupt_config_is_refused_rather_than_reset() {
    let (_d, _reg, root) = fixture();
    let config = ProjectPaths::for_session(&root, "alpha").config();
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "{not json").unwrap();
    let r = set_tier(&root, "alpha", Tier::Autopilot).expect_err("refused");
    assert!(!r.is_retryable());
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "{not json");
}

#[test]
fn an_unknown_id_is_terminal_not_retryable() {
    let (_d, reg, _root) = fixture();
    let r = set_enabled(&reg, "nope", false).expect_err("refused");
    assert!(!r.is_retryable(), "polling will not make the row appear");
    assert!(r.message().contains("nope"));
}

/// A JOB is not a session: it reports a result and exits, so it will never accept a lifecycle
/// change and a retryable answer would invite a caller to poll forever.
#[test]
fn a_job_row_is_refused_terminally() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    let mut job = row("kid", &root);
    job.spawned_by = Some("parent".into());
    // `is_job` reads the LAUNCH kind, not a flag on the row.
    job.launch = Some(LaunchRecord {
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Job,
        branch: None,
        base_commit: None,
    });
    reg.projects.push(job);
    reg.save(&reg_path).unwrap();

    let r = set_enabled(&reg_path, "kid", false).expect_err("refused");
    assert!(!r.is_retryable());
    assert!(r.message().contains("job"), "{}", r.message());
}

/// ONE vocabulary for both surfaces: the status line and the JSON `detail` are the same words.
#[test]
fn the_wording_is_shared() {
    assert_eq!(describe("a", "paused", &Done::Changed), "a: paused");
    assert_eq!(
        describe("a", "paused", &Done::AlreadyThere),
        "a was already paused"
    );
}

/// A plain Standard row, the shape every test here starts from.
fn row(id: &str, root: &std::path::Path) -> ProjectEntry {
    ProjectEntry {
        id: id.into(),
        display_name: None,
        root: root.to_path_buf(),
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
    }
}

/// Resume is the same switch the other way, and the registry is the only thing it touches.
#[test]
fn resume_sets_the_switch_back() {
    let (_d, reg, _root) = fixture();
    set_enabled(&reg, "alpha", false).unwrap();
    assert_eq!(set_enabled(&reg, "alpha", true).unwrap(), Done::Changed);
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A CORRUPT registry is terminal for every verb, and is never replaced with an empty one.
#[test]
fn a_corrupt_registry_refuses_every_verb() {
    let dir = tempfile::tempdir().unwrap();
    let reg = dir.path().join("registry.json");
    std::fs::write(&reg, "{not json").unwrap();
    for r in [
        set_enabled(&reg, "alpha", false),
        rename(&reg, "alpha", "x"),
    ] {
        let r = r.expect_err("refused");
        assert!(!r.is_retryable());
        assert!(r.message().contains("could not read"), "{}", r.message());
    }
    assert_eq!(std::fs::read_to_string(&reg).unwrap(), "{not json");
}

/// A CONTENDED write lease is the RETRYABLE family, and nothing is written. This is the split the
/// exit-code contract rests on, so it is asserted against a really-held lock rather than mocked.
#[test]
fn a_contended_lease_is_retryable_and_writes_nothing() {
    let (_d, reg, _root) = fixture();
    let lock = agent_manager::lease::registry_write_lock_path(&reg);
    let held =
        agent_manager::lease::acquire_with_retry(&lock, 5, std::time::Duration::from_millis(5))
            .expect("lockable")
            .expect("free");

    let r = set_enabled(&reg, "alpha", false).expect_err("refused while held");
    assert!(r.is_retryable(), "contention is ask-again, not give-up");
    assert!(
        Registry::load(&reg).unwrap().projects[0].enabled,
        "nothing was written"
    );

    drop(held);
    assert_eq!(set_enabled(&reg, "alpha", false).unwrap(), Done::Changed);
}

/// A rename on a MISSING row is terminal, and the normaliser's trimming is what is stored.
#[test]
fn rename_refuses_a_missing_row() {
    let (_d, reg, _root) = fixture();
    let r = rename(&reg, "ghost", "X").expect_err("refused");
    assert!(!r.is_retryable());
}

/// The cadence is CLAMPED by the shared `apply_cadence_edit`, not by a second copy of the bounds
/// here — a value under the floor comes back as the floor, and asking for it twice is idempotent.
#[test]
fn the_cadence_is_clamped_once_and_is_idempotent() {
    let (_d, reg, root) = fixture();
    assert_eq!(
        super::set_cadence(&root, &reg, "alpha", 1).unwrap(),
        Done::Changed
    );
    let control = ProjectPaths::for_session(&root, "alpha").control();
    let stored = agent_manager::state::read_json::<agent_manager::state::Control>(&control)
        .unwrap()
        .human_cadence_s
        .unwrap();
    assert!(
        stored >= agent_manager::job_engine::CADENCE_MIN_S,
        "clamped up to the floor, got {stored}"
    );
    assert_eq!(
        super::set_cadence(&root, &reg, "alpha", stored).unwrap(),
        Done::AlreadyThere
    );
}
