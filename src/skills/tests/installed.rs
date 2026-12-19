use std::fs;
use std::path::Path;

use crate::registry::Engine;

use super::{INSTALL_COMMAND, installed};

fn put(dir: &Path, rel: &str) {
    let file = dir.join(rel).join("SKILL.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "x").unwrap();
}

#[test]
fn each_engine_finds_a_skill_in_its_own_folder_in_the_project_or_home() {
    let root = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let (root, home) = (root.path(), home.path());
    for engine in [Engine::Claude, Engine::Codex] {
        assert!(!installed(root, Some(home), engine, "pmtui-worker"));
    }

    put(home, ".agents/skills/pmtui-worker");
    assert!(installed(root, Some(home), Engine::Codex, "pmtui-worker"));
    assert!(!installed(root, None, Engine::Codex, "pmtui-worker"));
    assert!(!installed(root, Some(home), Engine::Claude, "pmtui-worker"));

    put(root, ".claude/skills/pmtui-worker");
    assert!(installed(root, None, Engine::Claude, "pmtui-worker"));
    assert!(!installed(root, None, Engine::Claude, "pmtui-spawn"));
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
    let pin = concat!("hung-phan/pmtui@v", env!("CARGO_PKG_VERSION"), " ");
    assert!(INSTALL_COMMAND.contains(pin), "pinned to this release");
}
