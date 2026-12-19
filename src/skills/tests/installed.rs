use std::fs;
use std::path::Path;

use crate::registry::Engine;

use super::{INSTALL_COMMAND, LEGACY_SKILL_NAMES, UserSkillDirs, installed, legacy_project_dirs};

fn put(dir: &Path, rel: &str) {
    let file = dir.join(rel).join("SKILL.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "x").unwrap();
}

#[test]
fn each_engine_finds_a_skill_in_its_own_folder_in_the_project_or_home() {
    let root = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let (root, home) = (root.path(), &UserSkillDirs::under(home.path()));
    let none = &UserSkillDirs::default();
    for engine in [Engine::Claude, Engine::Codex] {
        assert!(!installed(root, home, engine, "pmtui-worker"));
    }

    put(home.home.as_ref().unwrap(), ".agents/skills/pmtui-worker");
    assert!(installed(root, home, Engine::Codex, "pmtui-worker"));
    assert!(!installed(root, none, Engine::Codex, "pmtui-worker"));
    assert!(!installed(root, home, Engine::Claude, "pmtui-worker"));

    put(root, ".claude/skills/pmtui-worker");
    assert!(installed(root, none, Engine::Claude, "pmtui-worker"));
    assert!(!installed(root, none, Engine::Claude, "pmtui-spawn"));
}

#[test]
fn claude_reads_the_config_folder_it_is_given() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    put(config.path(), "skills/pmtui-worker");
    let user = UserSkillDirs {
        home: None,
        claude: Some(config.path().to_path_buf()),
    };
    assert!(installed(
        root.path(),
        &user,
        Engine::Claude,
        "pmtui-worker"
    ));
    assert!(!installed(
        root.path(),
        &user,
        Engine::Codex,
        "pmtui-worker"
    ));
}

#[test]
fn legacy_folders_never_resolve_into_the_users_own_skills() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let user = UserSkillDirs::under(home);
    let old = LEGACY_SKILL_NAMES[0];
    put(home, &format!(".agents/skills/{old}"));
    // A session started in `~`: its project folders ARE the user's folders.
    assert!(legacy_project_dirs(home, &user).is_empty());

    let project = tempfile::tempdir().unwrap();
    let project = project.path();
    fs::create_dir_all(project.join(".claude")).unwrap();
    std::os::unix::fs::symlink(home.join(".agents/skills"), project.join(".claude/skills"))
        .unwrap();
    // A project whose skills folder links out of it.
    assert!(legacy_project_dirs(project, &user).is_empty());

    put(project, &format!(".agents/skills/{old}"));
    assert_eq!(
        legacy_project_dirs(project, &user),
        [project.join(".agents/skills").join(old)]
    );
}

#[test]
fn the_install_command_names_every_skill_a_session_uses() {
    for name in [
        super::WORKER_SKILL_NAME,
        super::SPAWN_SKILL_NAME,
        super::MESSAGE_SKILL_NAME,
        super::COORDINATOR_SKILL_NAME,
    ] {
        assert!(INSTALL_COMMAND.contains(name), "{name}");
    }
    assert!(!INSTALL_COMMAND.contains("pmtui-decider"));
    let pin = concat!("hung-phan/pmtui#v", env!("CARGO_PKG_VERSION"), " ");
    assert!(INSTALL_COMMAND.contains(pin), "pinned to this release");
}
