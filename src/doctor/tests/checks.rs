use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::super::{
    Check, CheckStatus, DoctorOptions, NativeProbe, OverallStatus, RuntimeProbe, inspect_with,
};
use crate::job::{
    AgentLoopState, DeciderOutcome, DeciderPolicy, DeciderRun, DeciderTarget, ParkedAdvice,
};
use crate::registry::Engine;
use crate::skills::UserSkillDirs;
use crate::state::{ProjectPaths, RiskClass};
use crate::tmux::{session_name, supervisor_session_name};

#[derive(Debug, Clone)]
struct FakeProbe {
    binaries: BTreeSet<String>,
    tmux_version: Result<String, String>,
    tmux_sessions: Result<Vec<String>, String>,
    dead_sessions: BTreeSet<String>,
    pane_error: Option<String>,
    /// Which variable says a desktop session is reachable, as `NativeProbe` captures it. Stated here
    /// rather than read from the environment so "there is no desktop" is a test input — edition 2024
    /// forbids `set_var`, and a test that mutated the environment would steer its neighbours anyway.
    desktop: Option<&'static str>,
    /// Whether anything owns `org.freedesktop.Notifications`, or `None` for "could not ask".
    /// A test input for the same reason `desktop` is: the real reading shells out to `gdbus`.
    notification_daemon: Option<bool>,
}

impl FakeProbe {
    fn healthy(sessions: Vec<String>) -> Self {
        Self {
            binaries: ["claude", "codex", "notify-send"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            tmux_version: Ok("tmux 3.5".into()),
            tmux_sessions: Ok(sessions),
            dead_sessions: BTreeSet::new(),
            pane_error: None,
            desktop: Some("DBUS_SESSION_BUS_ADDRESS"),
            notification_daemon: Some(true),
        }
    }
}

impl RuntimeProbe for FakeProbe {
    fn binary_on_path(&self, binary: &str) -> bool {
        self.binaries.contains(binary)
    }

    fn desktop_session(&self) -> Option<&'static str> {
        self.desktop
    }

    fn notification_daemon(&self) -> Option<bool> {
        self.notification_daemon
    }

    fn tmux_version(&self) -> Result<String, String> {
        self.tmux_version.clone()
    }

    fn tmux_sessions(&self, _socket: &str) -> Result<Vec<String>, String> {
        self.tmux_sessions.clone()
    }

    fn tmux_pane_dead(&self, _socket: &str, session: &str) -> Result<bool, String> {
        if let Some(error) = &self.pane_error {
            Err(error.clone())
        } else {
            Ok(self.dead_sessions.contains(session))
        }
    }
}

fn options(dir: &TempDir) -> DoctorOptions {
    DoctorOptions {
        registry: dir.path().join("registry.json"),
        socket: "doctor-test".into(),
        user_skills: Default::default(),
    }
}

fn project(id: &str, root: &Path, enabled: bool, engine: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "root": root,
        "enabled": enabled,
        "engine": engine
    })
}

fn write_registry(path: &Path, projects: Vec<serde_json::Value>) {
    fs::write(
        path,
        serde_json::to_vec_pretty(&serde_json::json!({ "projects": projects })).unwrap(),
    )
    .unwrap();
}

const SKILLS: [&str; 4] = [
    crate::skills::WORKER_SKILL_NAME,
    crate::skills::SPAWN_SKILL_NAME,
    crate::skills::MESSAGE_SKILL_NAME,
    crate::skills::COORDINATOR_SKILL_NAME,
];

fn skill_dir(dir: &Path, engine_dir: &str, name: &str) -> std::path::PathBuf {
    dir.join(engine_dir).join("skills").join(name)
}

fn put_skill(dir: &Path, engine_dir: &str, name: &str) {
    let skill = skill_dir(dir, engine_dir, name);
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "x").unwrap();
}

fn seed_project(root: &Path, id: &str, engine: Engine) {
    let paths = ProjectPaths::for_session(root, id);
    fs::create_dir_all(paths.state_dir()).unwrap();
    fs::write(paths.config(), b"{}").unwrap();
    fs::write(paths.control(), b"{}").unwrap();
    fs::write(
        paths.pmstate(),
        serde_json::to_vec_pretty(&AgentLoopState::fresh(engine, None, 10)).unwrap(),
    )
    .unwrap();
    for engine_dir in [".claude", ".agents"] {
        for skill in SKILLS {
            put_skill(root, engine_dir, skill);
        }
    }
}

fn check<'a>(checks: &'a [Check], id: &str) -> &'a Check {
    checks
        .iter()
        .find(|check| check.id == id)
        .unwrap_or_else(|| panic!("missing check {id}: {checks:#?}"))
}

#[test]
fn a_healthy_project_passes_every_check() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );
    let expected = session_name("alpha", &root);

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(vec![expected]));

    assert_eq!(report.status, OverallStatus::Pass, "{report:#?}");
    assert!(
        report
            .checks
            .iter()
            .all(|check| check.status == CheckStatus::Pass)
    );
    assert_eq!(
        check(&report.checks, "project.0.state").summary,
        "alpha ledger is valid"
    );
    assert_eq!(
        check(&report.checks, "project.0.driver").summary,
        "alpha has no driver record yet"
    );
}

#[test]
fn missing_and_malformed_registries_are_distinct() {
    let dir = TempDir::new().unwrap();
    let probe = FakeProbe::healthy(Vec::new());

    let missing = inspect_with(&options(&dir), &probe);
    assert_eq!(missing.status, OverallStatus::Warn);
    assert_eq!(check(&missing.checks, "registry").status, CheckStatus::Warn);

    fs::write(&options(&dir).registry, b"{not-json").unwrap();
    let malformed = inspect_with(&options(&dir), &probe);
    assert_eq!(malformed.status, OverallStatus::Fail);
    assert_eq!(
        check(&malformed.checks, "registry").status,
        CheckStatus::Fail
    );
}

#[test]
fn unreadable_registry_is_a_failure() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(&options(&dir).registry).unwrap();

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(check(&report.checks, "registry").status, CheckStatus::Fail);
    assert!(
        check(&report.checks, "registry")
            .summary
            .contains("could not be read")
    );
}

#[test]
fn registry_entries_reject_blank_duplicate_and_relative_identity() {
    let dir = TempDir::new().unwrap();
    write_registry(
        &options(&dir).registry,
        vec![
            project("", Path::new("relative"), true, "claude"),
            project("same", Path::new("relative-a"), true, "claude"),
            project("same", Path::new("relative-b"), true, "codex"),
        ],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    for index in 0..3 {
        assert_eq!(
            check(&report.checks, &format!("registry.entry.{index}")).status,
            CheckStatus::Fail
        );
    }
}

#[test]
fn missing_roots_fail_only_for_enabled_projects() {
    let dir = TempDir::new().unwrap();
    let enabled = dir.path().join("enabled-missing");
    let disabled = dir.path().join("disabled-missing");
    write_registry(
        &options(&dir).registry,
        vec![
            project("enabled", &enabled, true, "claude"),
            project("disabled", &disabled, false, "codex"),
        ],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(
        check(&report.checks, "project.0.root").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "project.1.root").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "project.0.state").status,
        CheckStatus::Skip
    );
}

#[test]
fn disabled_projects_do_not_require_worker_or_decider_executables() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("disabled");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "disabled", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("disabled", &root, false, "claude")],
    );
    let probe = FakeProbe {
        binaries: ["notify-send"].into_iter().map(str::to_owned).collect(),
        tmux_version: Ok("tmux 3.5".into()),
        tmux_sessions: Ok(Vec::new()),
        dead_sessions: BTreeSet::new(),
        pane_error: None,
        desktop: Some("DBUS_SESSION_BUS_ADDRESS"),
        notification_daemon: Some(true),
    };

    let report = inspect_with(&options(&dir), &probe);

    assert!(
        report
            .checks
            .iter()
            .all(|check| !check.id.starts_with("worker.") && !check.id.starts_with("decider."))
    );
}

#[test]
fn corrupt_state_missing_skill_and_engine_mismatch_are_reported() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Codex);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(
        paths.config(),
        br#"{"step_timeout_s":100,"coordinator_lease_s":20}"#,
    )
    .unwrap();
    fs::write(paths.control(), b"{broken").unwrap();
    fs::write(paths.driver(), b"{broken").unwrap();
    fs::remove_dir_all(skill_dir(
        &root,
        ".claude",
        crate::skills::WORKER_SKILL_NAME,
    ))
    .unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(
        check(&report.checks, "project.0.config").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "project.0.control").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "project.0.state").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "project.0.driver").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "project.0.skill").status,
        CheckStatus::Warn
    );
}

#[test]
fn malformed_state_and_a_missing_skill_are_reported() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("missing-skill");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "missing-skill", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "missing-skill");
    fs::write(paths.config(), b"{broken").unwrap();
    fs::write(paths.pmstate(), b"{broken").unwrap();
    fs::remove_dir_all(skill_dir(
        &root,
        ".claude",
        crate::skills::WORKER_SKILL_NAME,
    ))
    .unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("missing-skill", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(
        check(&report.checks, "project.0.config").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "project.0.state").status,
        CheckStatus::Fail
    );
    let skill = check(&report.checks, "project.0.skill");
    assert_eq!(skill.status, CheckStatus::Warn);
    assert_eq!(skill.summary, "missing-skill worker skill is not installed");
    assert_eq!(
        skill.remediation.as_deref(),
        Some(crate::skills::INSTALL_COMMAND)
    );
}

#[test]
fn doctor_finds_a_skill_in_the_project_or_the_home_for_the_row_engine() {
    let dir = TempDir::new().unwrap();
    let home = dir.path().join("home");
    let mut projects = Vec::new();
    for id in ["project", "home", "other-engine", "missing"] {
        let root = dir.path().join(id);
        fs::create_dir(&root).unwrap();
        seed_project(&root, id, Engine::Codex);
        if id != "project" {
            fs::remove_dir_all(skill_dir(&root, ".agents", crate::skills::SPAWN_SKILL_NAME))
                .unwrap();
        }
        projects.push(project(id, &root, true, "codex"));
    }
    put_skill(&dir.path().join("other-engine"), ".claude", SKILLS[1]);
    projects.push(project("gone", &dir.path().join("gone"), true, "codex"));
    write_registry(&options(&dir).registry, projects);
    let spawn = |home: Option<&Path>, index: usize| {
        let mut options = options(&dir);
        options.user_skills = home.map(UserSkillDirs::under).unwrap_or_default();
        let report = inspect_with(&options, &FakeProbe::healthy(Vec::new()));
        check(&report.checks, &format!("project.{index}.spawn_skill")).clone()
    };

    assert_eq!(spawn(None, 0).status, CheckStatus::Pass);
    assert_eq!(spawn(None, 0).summary, "project spawn skill is installed");
    assert_eq!(spawn(None, 1).status, CheckStatus::Warn);
    put_skill(&home, ".agents", SKILLS[1]);
    assert_eq!(spawn(Some(&home), 1).status, CheckStatus::Pass);
    assert_eq!(
        spawn(Some(&home), 2).status,
        CheckStatus::Pass,
        "the home copy serves every Codex row"
    );
    assert_eq!(
        spawn(None, 2).status,
        CheckStatus::Warn,
        "a Claude copy does not serve Codex"
    );
    assert_eq!(spawn(None, 3).status, CheckStatus::Warn);
    assert_eq!(
        spawn(Some(&home), 4).status,
        CheckStatus::Skip,
        "a missing root skips it"
    );
}

#[test]
fn doctor_accepts_any_skill_copy_and_names_the_folders_an_older_pmtui_wrote() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Codex);
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "codex")],
    );
    let report = || inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    assert!(
        report()
            .checks
            .iter()
            .all(|c| c.id != "project.0.legacy_skills"),
        "a clean project has no legacy check"
    );

    let copy = skill_dir(&root, ".agents", crate::skills::SPAWN_SKILL_NAME).join("SKILL.md");
    fs::write(&copy, "a text from another release").unwrap();
    let legacy = skill_dir(&root, ".claude", crate::skills::LEGACY_SKILL_NAMES[0]);
    fs::create_dir_all(&legacy).unwrap();
    let report = report();

    let spawn = check(&report.checks, "project.0.spawn_skill");
    assert_eq!(
        spawn.status,
        CheckStatus::Pass,
        "doctor does not compare text"
    );
    let old = check(&report.checks, "project.0.legacy_skills");
    assert_eq!(old.status, CheckStatus::Warn);
    assert_eq!(
        old.remediation.as_deref(),
        Some(format!("rm -rf '{}'", legacy.display()).as_str())
    );
}

#[test]
fn the_legacy_remediation_quotes_each_path() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("it's");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Codex);
    let legacy = skill_dir(&root, ".agents", crate::skills::LEGACY_SKILL_NAMES[0]);
    fs::create_dir_all(&legacy).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "codex")],
    );
    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    let old = check(&report.checks, "project.0.legacy_skills");
    let quoted = format!("'{}'", legacy.display().to_string().replace('\'', "'\\''"));
    assert_eq!(old.remediation, Some(format!("rm -rf {quoted}")));
    assert!(old.remediation.as_deref().unwrap().contains("/it'\\''s/"));
}

#[test]
fn missing_worker_fails_but_optional_capabilities_warn() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );
    let probe = FakeProbe {
        binaries: BTreeSet::new(),
        tmux_version: Err("tmux not found".into()),
        tmux_sessions: Err("must not be called".into()),
        dead_sessions: BTreeSet::new(),
        pane_error: None,
        desktop: Some("DBUS_SESSION_BUS_ADDRESS"),
        notification_daemon: Some(true),
    };

    let report = inspect_with(&options(&dir), &probe);

    assert_eq!(
        check(&report.checks, "worker.claude").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "decider.claude").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "notification.notify-send").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "tmux.version").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "tmux.sessions").status,
        CheckStatus::Skip
    );
}

#[test]
fn tmux_inventory_warns_about_missing_expected_and_leftover_sessions() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );
    let probe = FakeProbe::healthy(vec!["pm-unregistered".into(), "pmsup-stale".into()]);

    let report = inspect_with(&options(&dir), &probe);

    assert_eq!(
        check(&report.checks, "tmux.session.0").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "tmux.unregistered").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "tmux.supervisors.stale").status,
        CheckStatus::Warn
    );
}

#[test]
fn runtime_artifacts_are_checked_without_treating_absence_as_failure() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(paths.needs_you(), b"{broken").unwrap();
    fs::write(paths.checkpoint(), b"{broken").unwrap();
    fs::write(paths.answers(), b"{broken").unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    for id in ["project.0.marker", "project.0.checkpoint"] {
        let check = check(&report.checks, id);
        assert_eq!(check.status, CheckStatus::Warn, "{check:#?}");
        assert!(check.remediation.is_some(), "{check:#?}");
    }
    let answers = check(&report.checks, "project.0.answers");
    assert_eq!(answers.status, CheckStatus::Fail, "{answers:#?}");
    assert!(answers.remediation.is_some(), "{answers:#?}");
}

#[test]
fn autopilot_requires_a_goal_and_control_cadence_must_be_bounded() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(paths.config(), br#"{"autonomy":"autopilot"}"#).unwrap();
    fs::write(paths.control(), br#"{"human_cadence_s":1}"#).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let missing = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    assert_eq!(
        check(&missing.checks, "project.0.goal").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&missing.checks, "project.0.control").status,
        CheckStatus::Fail
    );

    fs::write(paths.brief(), "Finish the parser migration.").unwrap();
    fs::write(paths.control(), br#"{"human_cadence_s":300}"#).unwrap();
    let valid = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    assert_eq!(
        check(&valid.checks, "project.0.goal").status,
        CheckStatus::Pass
    );
    assert_eq!(
        check(&valid.checks, "project.0.control").status,
        CheckStatus::Pass
    );
}

#[cfg(unix)]
#[test]
fn runtime_artifact_symlinks_are_rejected_without_following_them() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    let target = dir.path().join("outside.json");
    fs::write(&target, br#"{"seq":1,"state":"working"}"#).unwrap();
    symlink(&target, paths.needs_you()).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    let marker = check(&report.checks, "project.0.marker");
    assert_eq!(marker.status, CheckStatus::Warn);
    assert!(
        marker
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("regular file")),
        "{marker:#?}"
    );
}

#[test]
fn runtime_marker_variants_answers_and_nonregular_files_are_classified() {
    let dir = TempDir::new().unwrap();
    let working_root = dir.path().join("working");
    let blocked_root = dir.path().join("blocked");
    for (root, id) in [(&working_root, "working"), (&blocked_root, "blocked")] {
        fs::create_dir(root).unwrap();
        seed_project(root, id, Engine::Claude);
    }
    let working = ProjectPaths::for_session(&working_root, "working");
    fs::write(
        working.needs_you(),
        br#"{"seq":2,"state":"working","status":"running tests"}"#,
    )
    .unwrap();
    fs::write(working.answers(), b"[]").unwrap();
    let blocked = ProjectPaths::for_session(&blocked_root, "blocked");
    fs::write(
        blocked.needs_you(),
        br#"{"seq":3,"state":"blocked","stops":[]}"#,
    )
    .unwrap();
    fs::create_dir(blocked.answers()).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![
            project("working", &working_root, true, "claude"),
            project("blocked", &blocked_root, true, "claude"),
        ],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert!(
        check(&report.checks, "project.0.marker")
            .summary
            .contains("working")
    );
    assert_eq!(
        check(&report.checks, "project.0.answers").status,
        CheckStatus::Pass
    );
    assert!(
        check(&report.checks, "project.1.marker")
            .summary
            .contains("blocked")
    );
    assert!(
        check(&report.checks, "project.1.answers")
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("regular file"))
    );
}

#[test]
fn unreadable_session_inventory_is_a_recoverable_failure() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );
    let sessions = root.join(".project-state/sessions");
    fs::remove_dir_all(&sessions).unwrap();
    fs::write(&sessions, "not a directory").unwrap();

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(
        check(&report.checks, "project-state.orphans.0").status,
        CheckStatus::Fail
    );
}

#[test]
fn pending_lower_sequence_markers_and_orphan_state_are_recovery_warnings() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(paths.config(), br#"{"autonomy":"autopilot"}"#).unwrap();
    fs::write(paths.brief(), "Resolve the parser decision.").unwrap();
    let mut ledger = AgentLoopState::fresh(Engine::Claude, None, 10);
    ledger.last_marker_seq = 5;
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    fs::write(
        paths.needs_you(),
        br#"{"seq":4,"state":"working","status":"older report"}"#,
    )
    .unwrap();
    fs::create_dir_all(root.join(".project-state/sessions/orphan-session")).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(
        check(&report.checks, "project.0.marker").status,
        CheckStatus::Warn
    );
    assert!(
        check(&report.checks, "project.0.marker")
            .summary
            .contains("pending pmd acceptance")
    );
    let orphan = check(&report.checks, "project-state.orphans.0");
    assert_eq!(orphan.status, CheckStatus::Warn);
    assert!(orphan.summary.contains("orphan"), "{orphan:#?}");
}

#[test]
fn standard_row_decider_debt_is_inconsistent_and_its_terminal_is_stale() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    let mut ledger = AgentLoopState::fresh(Engine::Claude, None, 10);
    ledger.advice_inflight = Some(ParkedAdvice {
        seq: 5,
        stop_ids: Vec::new(),
        pane_dialog: true,
    });
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );
    let supervisor = supervisor_session_name("alpha", &root, 5);

    let report = inspect_with(
        &options(&dir),
        &FakeProbe::healthy(vec![session_name("alpha", &root), supervisor.clone()]),
    );

    assert_eq!(
        check(&report.checks, "project.0.decider").status,
        CheckStatus::Warn
    );
    assert!(
        report
            .checks
            .iter()
            .all(|check| check.id != "tmux.supervisor.0")
    );
    assert!(
        check(&report.checks, "tmux.supervisors.stale")
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains(&supervisor))
    );
}

#[test]
fn active_and_stale_decider_terminals_are_distinguished() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(paths.config(), br#"{"autonomy":"autopilot"}"#).unwrap();
    fs::write(paths.brief(), "Resolve the parser decision.").unwrap();
    let mut ledger = AgentLoopState::fresh(Engine::Claude, None, 10);
    ledger.advice_inflight = Some(ParkedAdvice {
        seq: 7,
        stop_ids: vec!["decision-1".into()],
        pane_dialog: false,
    });
    ledger.decider_runs.push(DeciderRun {
        seq: 7,
        started_at: 10,
        finished_at: None,
        engine: Engine::Claude,
        model: None,
        target: DeciderTarget::Marker,
        question: "which parser?".into(),
        options: vec!["serde".into(), "custom".into()],
        reported_kind: None,
        effect: None,
        policy: DeciderPolicy {
            kind: crate::pmstate::StopKind::Ambiguity,
            labelled_risk: RiskClass::Low,
            effective_risk: RiskClass::Low,
        },
        outcome: DeciderOutcome::Consulting,
    });
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );
    let worker = session_name("alpha", &root);
    let active = supervisor_session_name("alpha", &root, 7);
    let stale = supervisor_session_name("alpha", &root, 6);

    let probe = FakeProbe::healthy(vec![worker, active.clone(), stale.clone()]);
    let report = inspect_with(&options(&dir), &probe);

    assert_eq!(
        check(&report.checks, "tmux.supervisor.0").status,
        CheckStatus::Pass
    );
    let leftovers = check(&report.checks, "tmux.supervisors.stale");
    assert_eq!(leftovers.status, CheckStatus::Warn);
    assert!(
        leftovers
            .detail
            .as_deref()
            .is_some_and(|d| d.contains(&stale))
    );
    assert!(
        leftovers
            .detail
            .as_deref()
            .is_some_and(|d| !d.contains(&active))
    );

    let mut dead = probe.clone();
    dead.dead_sessions.insert(active.clone());
    let dead_report = inspect_with(&options(&dir), &dead);
    assert!(
        check(&dead_report.checks, "tmux.supervisor.0")
            .summary
            .contains("pane has exited")
    );

    let mut unknown = probe;
    unknown.pane_error = Some("tmux probe failed".into());
    let unknown_report = inspect_with(&options(&dir), &unknown);
    assert!(
        check(&unknown_report.checks, "tmux.supervisor.0")
            .summary
            .contains("could not be verified")
    );
}

#[test]
fn valid_optional_runtime_artifacts_and_bounds_are_reported() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(
        paths.needs_you(),
        br#"{"seq":6,"state":"monitoring","next_check_s":300}"#,
    )
    .unwrap();
    fs::write(paths.checkpoint(), br#"{"version":1,"seq":3}"#).unwrap();
    let answers: Vec<_> = (0..=crate::state::ANSWERS_MAX)
        .map(|index| {
            serde_json::json!({
                "stop_id": format!("stop-{index}"),
                "answer": "continue",
                "answered_by": "user",
                "answered_at": index as i64
            })
        })
        .collect();
    fs::write(paths.answers(), serde_json::to_vec(&answers).unwrap()).unwrap();
    fs::write(
        paths.driver(),
        br#"{"step_id":1,"pane":"pm-alpha","spawned_at":1,"deadline":2,"exit_reason":"running"}"#,
    )
    .unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert!(
        check(&report.checks, "project.0.marker")
            .summary
            .contains("monitoring")
    );
    assert_eq!(
        check(&report.checks, "project.0.marker").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "project.0.checkpoint").status,
        CheckStatus::Pass
    );
    assert_eq!(
        check(&report.checks, "project.0.answers").status,
        CheckStatus::Warn
    );
    assert_eq!(
        check(&report.checks, "project.0.driver").status,
        CheckStatus::Pass
    );
}

#[test]
fn blank_unreadable_and_not_yet_seeded_state_have_distinct_recovery_results() {
    let dir = TempDir::new().unwrap();
    let blank_root = dir.path().join("blank");
    let unreadable_root = dir.path().join("unreadable");
    let empty_root = dir.path().join("empty");
    for root in [&blank_root, &unreadable_root] {
        fs::create_dir(root).unwrap();
        seed_project(
            root,
            root.file_name().unwrap().to_str().unwrap(),
            Engine::Claude,
        );
        let id = root.file_name().unwrap().to_str().unwrap();
        let paths = ProjectPaths::for_session(root, id);
        fs::write(paths.config(), br#"{"autonomy":"autopilot"}"#).unwrap();
    }
    let blank_paths = ProjectPaths::for_session(&blank_root, "blank");
    fs::write(blank_paths.brief(), "   ").unwrap();
    fs::remove_file(ProjectPaths::for_session(&unreadable_root, "unreadable").brief()).ok();
    fs::create_dir(ProjectPaths::for_session(&unreadable_root, "unreadable").brief()).unwrap();
    fs::create_dir(&empty_root).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![
            project("blank", &blank_root, true, "claude"),
            project("unreadable", &unreadable_root, true, "claude"),
            project("empty", &empty_root, true, "claude"),
        ],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert!(
        check(&report.checks, "project.0.goal")
            .summary
            .contains("blank")
    );
    assert!(
        check(&report.checks, "project.1.goal")
            .summary
            .contains("could not be read")
    );
    assert_eq!(
        check(&report.checks, "project.2.config").status,
        CheckStatus::Warn
    );
    assert!(
        check(&report.checks, "project.2.state")
            .summary
            .contains("no ledger")
    );
    assert!(
        check(&report.checks, "project-state.orphans.2")
            .summary
            .contains("no orphan")
    );
}

#[test]
fn oversized_runtime_json_and_missing_decider_terminal_are_recovery_warnings() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("alpha");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "alpha", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "alpha");
    fs::write(paths.config(), br#"{"autonomy":"autopilot"}"#).unwrap();
    fs::write(paths.brief(), "Resolve the pending decision.").unwrap();
    fs::write(paths.needs_you(), vec![b' '; 1024 * 1024 + 1]).unwrap();
    let mut ledger = AgentLoopState::fresh(Engine::Claude, None, 10);
    ledger.advice_inflight = Some(ParkedAdvice {
        seq: 11,
        stop_ids: Vec::new(),
        pane_dialog: true,
    });
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("alpha", &root, true, "claude")],
    );

    let report = inspect_with(
        &options(&dir),
        &FakeProbe::healthy(vec![session_name("alpha", &root)]),
    );

    assert!(
        check(&report.checks, "project.0.marker")
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("maximum diagnostic size"))
    );
    assert_eq!(
        check(&report.checks, "tmux.supervisor.0").status,
        CheckStatus::Warn
    );
}

/// AN INSTALLED NOTIFIER WITH NOWHERE TO SEND IS NOT A PASS.
///
/// This is the case the check used to get wrong, and the one that matters: over SSH, in a container, or
/// from a cron job, `notify-send` is on PATH and every delivery fails with the D-Bus `ServiceUnknown`
/// error. `escalation::transport` already warns and latches the transport off when that happens, so the
/// doctor was the only part of the tool telling a human their escalations were fine. Escalation is how
/// they learn a session is waiting for them, so this check has to be able to say no.
#[test]
fn notify_send_without_a_desktop_session_warns_instead_of_passing() {
    let dir = TempDir::new().unwrap();
    let with_desktop = FakeProbe::healthy(Vec::new());
    let headless = FakeProbe {
        desktop: None,
        ..FakeProbe::healthy(Vec::new())
    };

    let on_a_desktop = inspect_with(&options(&dir), &with_desktop);
    let over_ssh = inspect_with(&options(&dir), &headless);

    let desktop_check = check(&on_a_desktop.checks, "notification.notify-send");
    assert_eq!(desktop_check.status, CheckStatus::Pass);
    assert!(
        desktop_check.summary.contains("DBUS_SESSION_BUS_ADDRESS"),
        "a pass names the fact it stands on: {}",
        desktop_check.summary
    );

    let ssh_check = check(&over_ssh.checks, "notification.notify-send");
    assert_eq!(
        ssh_check.status,
        CheckStatus::Warn,
        "installed but undeliverable is not a pass: {}",
        ssh_check.summary
    );
    assert!(
        ssh_check
            .summary
            .contains("no desktop session is reachable"),
        "and it says why rather than just being yellow: {}",
        ssh_check.summary
    );
    assert!(
        ssh_check.summary.contains("ledger escalations still work"),
        "while making clear the escalation itself is not lost: {}",
        ssh_check.summary
    );
}

#[test]
fn tmux_list_failure_is_a_failure_without_session_guesses() {
    let dir = TempDir::new().unwrap();
    let probe = FakeProbe {
        binaries: ["notify-send"].into_iter().map(str::to_owned).collect(),
        tmux_version: Ok("tmux 3.5".into()),
        tmux_sessions: Err("permission denied".into()),
        dead_sessions: BTreeSet::new(),
        pane_error: None,
        desktop: Some("DBUS_SESSION_BUS_ADDRESS"),
        notification_daemon: Some(true),
    };

    let report = inspect_with(&options(&dir), &probe);

    assert_eq!(
        check(&report.checks, "tmux.sessions").status,
        CheckStatus::Fail
    );
    assert!(
        report
            .checks
            .iter()
            .all(|check| !check.id.starts_with("tmux.session."))
    );
}

#[test]
fn empty_tmux_socket_fails_without_running_tmux() {
    let dir = TempDir::new().unwrap();
    let probe = FakeProbe {
        binaries: ["notify-send"].into_iter().map(str::to_owned).collect(),
        tmux_version: Err("must not be called".into()),
        tmux_sessions: Err("must not be called".into()),
        dead_sessions: BTreeSet::new(),
        pane_error: None,
        desktop: Some("DBUS_SESSION_BUS_ADDRESS"),
        notification_daemon: Some(true),
    };
    let mut doctor_options = options(&dir);
    doctor_options.socket.clear();

    let report = inspect_with(&doctor_options, &probe);

    assert_eq!(
        check(&report.checks, "tmux.socket").status,
        CheckStatus::Fail
    );
    assert_eq!(
        check(&report.checks, "tmux.sessions").status,
        CheckStatus::Skip
    );
    assert!(report.checks.iter().all(|check| check.id != "tmux.version"));
}

/// Wait out the window in which a sibling test's fork still holds a just-written script's write
/// fd (CLOEXEC only takes effect at exec), which makes exec fail with ETXTBSY. The stubs here have
/// no side effects, so probing one by running it is harmless.
#[cfg(unix)]
fn wait_until_runnable(script: &std::path::Path) {
    const ETXTBSY: i32 = 26;
    for _ in 0..400 {
        match std::process::Command::new(script).arg("-V").output() {
            Err(error) if error.raw_os_error() == Some(ETXTBSY) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            _ => return,
        }
    }
    panic!("{} stayed busy", script.display());
}

#[cfg(unix)]
#[test]
fn native_probe_handles_version_sessions_no_server_and_path_permissions() {
    use std::os::unix::fs::PermissionsExt;

    use super::super::{NativeProbe, binary_in_path};

    let dir = TempDir::new().unwrap();
    let tmux = dir.path().join("tmux");
    fs::write(
        &tmux,
        "#!/bin/sh\nif [ \"$1\" = \"-V\" ]; then echo 'tmux fake'; exit 0; fi\nif [ \"$3\" = \"list-sessions\" ]; then printf 'one\\ntwo\\n'; exit 0; fi\nif [ \"$3\" = \"display-message\" ]; then echo 1; exit 0; fi\nexit 9\n",
    )
    .unwrap();
    fs::set_permissions(&tmux, fs::Permissions::from_mode(0o755)).unwrap();
    wait_until_runnable(&tmux);
    let probe = NativeProbe::with_tmux(tmux.clone());
    assert_eq!(probe.tmux_version().unwrap(), "tmux fake");
    assert_eq!(probe.tmux_sessions("doctor-test").unwrap(), ["one", "two"]);
    assert!(probe.tmux_pane_dead("doctor-test", "one").unwrap());

    let path = std::env::join_paths([dir.path()]).unwrap();
    assert!(binary_in_path("tmux", Some(&path)));
    fs::set_permissions(&tmux, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!binary_in_path("tmux", Some(&path)));
    assert!(!binary_in_path("missing", None));

    let no_server = dir.path().join("no-server");
    fs::write(
        &no_server,
        "#!/bin/sh\nprintf 'no server running on test\\n' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&no_server, fs::Permissions::from_mode(0o755)).unwrap();
    wait_until_runnable(&no_server);
    assert!(
        NativeProbe::with_tmux(no_server)
            .tmux_sessions("doctor-test")
            .unwrap()
            .is_empty()
    );

    let broken = dir.path().join("broken");
    fs::write(&broken, "#!/bin/sh\nprintf 'boom\\n' >&2\nexit 7\n").unwrap();
    fs::set_permissions(&broken, fs::Permissions::from_mode(0o755)).unwrap();
    wait_until_runnable(&broken);
    assert!(
        NativeProbe::with_tmux(broken)
            .tmux_sessions("doctor-test")
            .unwrap_err()
            .contains("boom")
    );
    assert!(
        NativeProbe::with_tmux(dir.path().join("broken"))
            .tmux_pane_dead("doctor-test", "one")
            .unwrap_err()
            .contains("boom")
    );

    let missing = NativeProbe::with_tmux(dir.path().join("missing-tmux"));
    assert!(
        missing
            .tmux_version()
            .unwrap_err()
            .contains("could not run")
    );
    assert!(
        missing
            .tmux_sessions("doctor-test")
            .unwrap_err()
            .contains("could not list")
    );
    assert!(
        missing
            .tmux_pane_dead("doctor-test", "one")
            .unwrap_err()
            .contains("could not inspect")
    );

    let silent = dir.path().join("silent");
    fs::write(&silent, "#!/bin/sh\nexit 8\n").unwrap();
    fs::set_permissions(&silent, fs::Permissions::from_mode(0o755)).unwrap();
    wait_until_runnable(&silent);
    assert!(
        NativeProbe::with_tmux(silent)
            .tmux_version()
            .unwrap_err()
            .contains("exited with")
    );
}

#[test]
fn public_run_is_read_only_when_the_registry_is_absent() {
    let dir = TempDir::new().unwrap();
    let doctor_options = DoctorOptions {
        registry: dir.path().join("missing.json"),
        socket: format!("doctor-native-{}", std::process::id()),
        user_skills: Default::default(),
    };

    let report = super::super::run(&doctor_options);

    assert_eq!(report.registry, doctor_options.registry);
    assert!(!doctor_options.registry.exists());
}

#[test]
fn managed_launches_need_tmux_3_0_for_their_session_environment() {
    let dir = TempDir::new().unwrap();
    for (version, status) in [
        ("tmux 3.5", CheckStatus::Pass),
        ("tmux 3.0a", CheckStatus::Pass),
        ("tmux next-3.6", CheckStatus::Pass),
        ("tmux 10.1", CheckStatus::Pass),
        ("tmux 2.9a", CheckStatus::Fail),
        ("tmux 1.8", CheckStatus::Fail),
        ("tmux master", CheckStatus::Warn),
        ("tmux 3", CheckStatus::Warn),
    ] {
        let probe = FakeProbe {
            tmux_version: Ok(version.into()),
            ..FakeProbe::healthy(Vec::new())
        };
        let report = inspect_with(&options(&dir), &probe);
        let managed = check(&report.checks, "tmux.managed_env");
        assert_eq!(managed.status, status, "{version}: {managed:#?}");
        if status != CheckStatus::Pass {
            assert!(
                managed
                    .remediation
                    .as_deref()
                    .is_some_and(|fix| fix.contains("3.0")),
                "{version}: {managed:#?}"
            );
        }
        assert_eq!(
            check(&report.checks, "tmux.version").status,
            CheckStatus::Pass,
            "{version}"
        );
    }

    let probe = FakeProbe {
        tmux_version: Err("tmux not found".into()),
        ..FakeProbe::healthy(Vec::new())
    };
    let report = inspect_with(&options(&dir), &probe);
    assert!(
        report
            .checks
            .iter()
            .all(|check| check.id != "tmux.managed_env"),
        "no tmux, nothing to check"
    );
}

/// A DEAD OR INTERMITTENT TURN-END HOOK IS REPORTED, because for claude that signal is the only proof
/// a turn ended and a session without it holds until the report-debt ceiling. Diagnosing this by hand
/// on a live session took reading a ledger, a file stat and an argv; it should take one command.
#[test]
fn a_turn_end_hook_that_misses_turns_is_a_warning() {
    let dir = TempDir::new().unwrap();
    // healthy: the signal keeps up with the reports. lagging: many reports, one signal — the live
    // shape (661 signals against 668 reports). silent: reports with the hook never firing at all.
    let cases = [
        ("healthy", 20u64, Some(18usize)),
        ("lagging", 40, Some(1)),
        ("silent", 40, None),
    ];
    let mut rows = Vec::new();
    for (id, reports, turns) in cases {
        let root = dir.path().join(id);
        fs::create_dir(&root).unwrap();
        seed_project(&root, id, Engine::Claude);
        let paths = ProjectPaths::for_session(&root, id);
        let mut ledger: AgentLoopState =
            serde_json::from_slice(&fs::read(paths.pmstate()).unwrap()).unwrap();
        ledger.report_generation = reports;
        fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
        if let Some(turns) = turns {
            fs::create_dir_all(paths.daemon_dir()).unwrap();
            fs::write(paths.turn_signal(), vec![b'.'; turns]).unwrap();
        }
        rows.push(project(id, &root, true, "claude"));
    }
    write_registry(&options(&dir).registry, rows);

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    assert_eq!(
        check(&report.checks, "project.0.turn_signal").status,
        CheckStatus::Pass,
        "a hook keeping up with the reports is healthy"
    );
    let lagging = check(&report.checks, "project.1.turn_signal");
    assert_eq!(lagging.status, CheckStatus::Warn);
    assert!(
        lagging.summary.contains("only some turns"),
        "{}",
        lagging.summary
    );
    assert!(
        lagging
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("1 turn-end signals against 40 accepted reports")),
        "the numbers a human needs are shown: {:?}",
        lagging.detail
    );
    let silent = check(&report.checks, "project.2.turn_signal");
    assert_eq!(silent.status, CheckStatus::Warn);
    assert!(silent.summary.contains("never fired"), "{}", silent.summary);
    // NEVER a failure: the hook is optional, and a fresh session has neither file nor reports.
    assert!(
        report
            .checks
            .iter()
            .filter(|c| c.id.ends_with("turn_signal"))
            .all(|c| c.status != CheckStatus::Fail)
    );
}

/// A FRESH SESSION IS NOT ACCUSED. No signal file and no reports yet is the ordinary starting state,
/// and so is a report or two landing before the first notification does.
#[test]
fn a_session_with_no_turns_yet_is_not_warned_about_its_hook() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("fresh");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "fresh", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("fresh", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));

    let fresh = check(&report.checks, "project.0.turn_signal");
    assert_eq!(fresh.status, CheckStatus::Pass, "{}", fresh.summary);
    assert!(fresh.summary.contains("no turn-end signal yet"));
}

/// FOUR ANSWERS, and the one that matters is the third: a session bus with NOTHING SERVING
/// NOTIFICATIONS. Measured on the machine this was written on — the env reading alone reported a
/// PASS, and `notify-send` failed with `ServiceUnknown` one command later.
#[test]
fn a_session_bus_with_no_notification_daemon_warns_instead_of_passing() {
    let dir = TempDir::new().unwrap();
    let cases = [
        (
            "a daemon owns the name",
            Some(true),
            CheckStatus::Pass,
            "owns org.freedesktop.Notifications",
        ),
        (
            "a bus with nothing on it",
            Some(false),
            CheckStatus::Warn,
            "nothing owns org.freedesktop.Notifications",
        ),
        (
            "the question could not be asked",
            None,
            CheckStatus::Pass,
            "delivery is unverified",
        ),
    ];
    for (label, daemon, want_status, want_text) in cases {
        let probe = FakeProbe {
            notification_daemon: daemon,
            ..FakeProbe::healthy(Vec::new())
        };
        let report = inspect_with(&options(&dir), &probe);
        let found = check(&report.checks, "notification.notify-send");
        assert_eq!(found.status, want_status, "{label}: {}", found.summary);
        assert!(
            found.summary.contains(want_text),
            "{label}: summary must say {want_text:?}: {}",
            found.summary
        );
    }
}

/// "Could not ask" must never read as either verdict — the same rule the installer's four answers
/// follow, where an unreachable GitHub is never "up to date".
#[test]
fn an_unaskable_bus_is_never_reported_as_working_or_broken() {
    let dir = TempDir::new().unwrap();
    let probe = FakeProbe {
        notification_daemon: None,
        ..FakeProbe::healthy(Vec::new())
    };
    let summary = check(
        &inspect_with(&options(&dir), &probe).checks,
        "notification.notify-send",
    )
    .summary
    .clone();
    assert!(
        !summary.contains("owns org.freedesktop.Notifications"),
        "{summary}"
    );
    assert!(!summary.contains("will fail"), "{summary}");
}

/// A doctor that can see only one of two program transports cannot answer "will an escalation
/// reach me". Absent `cmux` is not a failure: `pmd --notify` must name it before it is used.
#[test]
fn the_cmux_transport_is_reported_whether_or_not_it_is_installed() {
    let dir = TempDir::new().unwrap();
    let without = FakeProbe::healthy(Vec::new());
    let with_cmux = FakeProbe {
        binaries: ["claude", "codex", "notify-send", "cmux"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        ..FakeProbe::healthy(Vec::new())
    };

    let without_report = inspect_with(&options(&dir), &without);
    let absent = check(&without_report.checks, "notification.cmux");
    assert_eq!(absent.status, CheckStatus::Pass);
    assert!(absent.summary.contains("not on PATH"), "{}", absent.summary);

    let with_report = inspect_with(&options(&dir), &with_cmux);
    let present = check(&with_report.checks, "notification.cmux");
    assert_eq!(present.status, CheckStatus::Pass);
    assert!(
        present.summary.contains("--notify"),
        "a pass must say how to turn it on: {}",
        present.summary
    );
}

/// The `gdbus` reading itself: two answers and nothing else. Anything unrecognised is "could not
/// ask", never a guess, because this reading decides whether the doctor claims delivery works.
#[test]
fn name_has_owner_accepts_only_the_two_answers_gdbus_gives() {
    use crate::doctor::name_has_owner;

    assert_eq!(name_has_owner("(true,)\n"), Some(true));
    assert_eq!(name_has_owner("(false,)\n"), Some(false));
    assert_eq!(name_has_owner("  (true,)  "), Some(true));
    for junk in ["", "true", "(true)", "(true,) extra", "Error: no bus", "()"] {
        assert_eq!(name_has_owner(junk), None, "{junk:?} must not be a verdict");
    }
}

/// The real bus reading's own branches, driven through programs that ALREADY EXIST.
///
/// Two earlier shapes of this test were wrong in ways worth recording. It first shelled out to
/// whatever `gdbus` was on PATH, so it passed here and the coverage gate failed in CI, where there
/// is none. Its replacement wrote a fake `gdbus` to a temp dir and exec'd it — which flaked about
/// one run in ten under the parallel suite, because exec'ing a file the test just created races
/// sibling threads that fork.
///
/// So nothing is written: `echo` exits 0 with output that is not an answer, `false` exits non-zero,
/// and a path that does not exist cannot be spawned. The two real answers need no program at all —
/// [`name_has_owner`] is pure and is tested directly.
#[test]
fn the_bus_reading_handles_unparseable_output_a_refusal_and_a_missing_program() {
    // Exits 0 and prints the arguments, which are not `(true,)` or `(false,)`.
    assert_eq!(
        NativeProbe::with_gdbus("echo".into()).notification_daemon(),
        None
    );
    // Ran and refused: no bus to ask, so neither verdict is earned.
    assert_eq!(
        NativeProbe::with_gdbus("false".into()).notification_daemon(),
        None
    );
    // Not a program at all — the CI runner's case, and the reason there is no PATH pre-check.
    assert_eq!(
        NativeProbe::with_gdbus(TempDir::new().unwrap().path().join("not-here"))
            .notification_daemon(),
        None
    );
}

/// A CODEX ROW IS NOT WARNED ABOUT A HOOK pmd ITSELF DISREGARDS FOR CODEX.
///
/// `drive.rs` returns `None` from `blind_turn_signal_reason` for codex and both gates that read the
/// turn byte exempt that engine by name, because codex's notify is documented as not dependable. So
/// "the turn-end hook is firing for only some turns … restart the session" named a fault the
/// scheduler had already decided not to act on, with a remedy that cannot fix an engine-side
/// notify. Every other test for this check seeds claude, which is why the codex case went unnoticed.
/// → `docs/decisions.md`, "a shortfall is a ratio, not a count".
#[test]
fn a_codex_rows_turn_signal_is_advisory_rather_than_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("coder");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "coder", Engine::Codex);
    let paths = ProjectPaths::for_session(&root, "coder");
    // THE INTERMITTENT SHAPE: 1 turn against 40 reports, which on a claude row is a warning.
    let mut ledger: AgentLoopState =
        serde_json::from_slice(&fs::read(paths.pmstate()).unwrap()).unwrap();
    ledger.report_generation = 40;
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    fs::create_dir_all(paths.daemon_dir()).unwrap();
    fs::write(paths.turn_signal(), vec![b'.'; 1]).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("coder", &root, true, "codex")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    let check = report
        .checks
        .iter()
        .find(|c| c.id == "project.0.turn_signal")
        .expect("the turn-signal check ran");

    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "a codex row is not warned about it: {check:?}"
    );
    assert!(
        check.remediation.is_none(),
        "and is offered no restart it cannot be helped by: {check:?}"
    );
    assert!(
        check.summary.contains("advisory"),
        "the wording says why it is not a finding: {}",
        check.summary
    );
    // AND IT KEEPS BOTH NUMBERS. The first cut printed the byte count alone, so 1-of-40 and 1-of-1
    // read identically — `pmtui-codex` caught that a pass which drops the denominator has thrown
    // away the only thing a human could act on.
    assert!(
        check.summary.contains("1 fired") && check.summary.contains("40 reports"),
        "a pass still carries the counts: {}",
        check.summary
    );
}

/// A LATCHED DECIDER IS REPORTED, because nothing else says so. `latch_off` prints one stderr line
/// per run and then every policy-eligible decision escalates with no verdict, which a human reads as
/// "pmd keeps asking me things". Measured on a real fleet, not invented: see
/// `docs/decisions.md`, "three right refusals are not a broken decider".
#[test]
fn a_latched_decider_is_a_warning_with_its_reason_and_no_false_remedy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("coder");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "coder", Engine::Claude);
    let paths = ProjectPaths::for_session(&root, "coder");
    let mut ledger: AgentLoopState =
        serde_json::from_slice(&fs::read(paths.pmstate()).unwrap()).unwrap();
    ledger.decider_latched = true;
    ledger.decider_latch_reason = Some("3 consults in a row were unusable".into());
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("coder", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    let check = report
        .checks
        .iter()
        .find(|c| c.id == "project.0.decider_latch")
        .expect("the latch check ran");

    assert_eq!(check.status, CheckStatus::Warn);
    assert!(
        check
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("3 consults in a row")),
        "the reason is the evidence: {:?}",
        check.detail
    );
    // THE REMEDY MUST NOT PROMISE A RESTART — the flag is persisted on purpose
    // (`the_latch_never_falls_back_to_blanket_approval`) — and it must no longer claim nothing
    // clears the flag, because a probe now does. `pmtui-codex` caught that wording surviving the
    // change that made it false.
    let remedy = check.remediation.clone().unwrap_or_default();
    assert!(
        !remedy.contains("restart pmd"),
        "a restart does NOT clear it: {remedy}"
    );
    assert!(
        !remedy.contains("nothing clears this flag"),
        "a probe clears it now: {remedy}"
    );
    assert!(
        remedy.contains("probe consult an hour"),
        "the remedy must say the row retries itself: {remedy}"
    );
    assert!(
        remedy.contains("state.json"),
        "and still name the immediate undo: {remedy}"
    );
}

/// AND A ROW WITH NO LATCH GETS NO CHECK AT ALL, so a healthy fleet's doctor output is not padded
/// with a line about a feature that is working.
#[test]
fn an_unlatched_decider_adds_no_check() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("coder");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "coder", Engine::Claude);
    write_registry(
        &options(&dir).registry,
        vec![project("coder", &root, true, "claude")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    assert!(
        !report
            .checks
            .iter()
            .any(|c| c.id == "project.0.decider_latch"),
        "an unlatched decider is silent"
    );
}

/// AND IT DOES NOT REPORT AN ABSENT SIGNAL AS A ZERO. `unwrap_or(0)` made "the hook has not fired
/// yet" indistinguishable from "the file could not be read", which is the shape that would hide a
/// permissions fault behind a pass. A fresh codex row has no file at all.
#[test]
fn an_absent_codex_turn_signal_reads_as_none_yet_rather_than_zero() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("coder");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "coder", Engine::Codex);
    let paths = ProjectPaths::for_session(&root, "coder");
    let mut ledger: AgentLoopState =
        serde_json::from_slice(&fs::read(paths.pmstate()).unwrap()).unwrap();
    ledger.report_generation = 7;
    fs::write(paths.pmstate(), serde_json::to_vec_pretty(&ledger).unwrap()).unwrap();
    assert!(!paths.turn_signal().exists(), "no signal file was written");
    write_registry(
        &options(&dir).registry,
        vec![project("coder", &root, true, "codex")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    let check = report
        .checks
        .iter()
        .find(|c| c.id == "project.0.turn_signal")
        .expect("the turn-signal check ran");

    assert_eq!(check.status, CheckStatus::Pass);
    assert!(
        check.summary.contains("none yet") && check.summary.contains("7 reports"),
        "an absent file says so, and the denominator survives: {}",
        check.summary
    );
    assert!(
        !check.summary.contains("0 fired"),
        "absent is not zero: {}",
        check.summary
    );
}

/// AND AN UNREADABLE ONE SAYS SO. A REGULAR FILE where `.daemon/` belongs makes `metadata` fail
/// with `NotADirectory` — the error is produced by the filesystem rather than by a permission bit,
/// so this runs the same as root and as a user. Under `unwrap_or(0)` this printed "0", which is a
/// pass that hides a broken state directory.
#[test]
fn an_unreadable_codex_turn_signal_is_not_reported_as_a_zero() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("coder");
    fs::create_dir(&root).unwrap();
    seed_project(&root, "coder", Engine::Codex);
    let paths = ProjectPaths::for_session(&root, "coder");
    assert!(!paths.daemon_dir().exists(), "nothing created it yet");
    fs::write(paths.daemon_dir(), b"not a directory").unwrap();
    write_registry(
        &options(&dir).registry,
        vec![project("coder", &root, true, "codex")],
    );

    let report = inspect_with(&options(&dir), &FakeProbe::healthy(Vec::new()));
    let check = report
        .checks
        .iter()
        .find(|c| c.id == "project.0.turn_signal")
        .expect("the turn-signal check ran");

    assert!(
        check.summary.contains("unreadable"),
        "the pass admits it could not read the signal: {}",
        check.summary
    );
    assert!(
        !check.summary.contains("0 fired") && !check.summary.contains("none yet"),
        "unreadable is neither zero nor absent: {}",
        check.summary
    );
}
