//! Skill bodies shipped with pmtui, embedded at build time so tests can pin their text and the
//! consult can carry the decider. `skills/` is the published source: users install it with
//! [`INSTALL_COMMAND`], and pmtui writes no skill files. See docs/decisions.md, "the skills are
//! published through `npx skills`".

use std::path::{Path, PathBuf};

use crate::registry::Engine;

/// The worker loop protocol, which the nudge points at by [`WORKER_SKILL_NAME`].
pub const WORKER_SKILL_MD: &str = include_str!("../skills/pmtui-worker/SKILL.md");

/// The supervisor-consult reasoning protocol. Appended to the consult's `--system-prompt`,
/// because the consult runs `--bare` and so discovers no skills.
pub const DECIDER_SKILL_MD: &str = include_str!("../skills/pmtui-decider/SKILL.md");

/// The worker skill name the nudge triggers by.
pub const WORKER_SKILL_NAME: &str = "pmtui-worker";

/// The procedure an agent inside a managed session follows to hand independent work to a child
/// through `"$PMTUI_BIN" spawn`.
pub const SPAWN_SKILL_MD: &str = include_str!("../skills/pmtui-spawn/SKILL.md");

pub const SPAWN_SKILL_NAME: &str = "pmtui-spawn";

/// The procedure an agent follows to reach ANOTHER session's agent through
/// `"$PMTUI_BIN" message`.
pub const MESSAGE_SKILL_MD: &str = include_str!("../skills/pmtui-message/SKILL.md");

pub const MESSAGE_SKILL_NAME: &str = "pmtui-message";

/// The standing loop that turns `pmtui spawn` into a queue a session runs over many wakes.
pub const COORDINATOR_SKILL_MD: &str = include_str!("../skills/pmtui-coordinator/SKILL.md");

pub const COORDINATOR_SKILL_NAME: &str = "pmtui-coordinator";

/// The command that installs the published skills for both engines, pinned to this binary's
/// release so the skill text matches the commands it names. `install.sh` runs the same command.
pub const INSTALL_COMMAND: &str = concat!(
    "npx skills add hung-phan/pmtui@v",
    env!("CARGO_PKG_VERSION"),
    " -g -y -a claude-code -a codex --skill pmtui-worker pmtui-spawn pmtui-message pmtui-coordinator"
);

/// Skill folders older pmd/pmtui wrote into each project root, by names nothing reads now.
pub const LEGACY_SKILL_NAMES: [&str; 2] = ["agent-manager-worker", "agent-manager-coordinator"];

/// Whether `engine` finds the skill `name` in the project `root` or the user's `home`.
/// Claude's home folder is `$CLAUDE_CONFIG_DIR` when set, as `npx skills` installs there.
/// shortcut: skips parent directories and `CODEX_HOME`; widen it if a real install is reported
/// missing.
pub fn installed(root: &Path, home: Option<&Path>, engine: Engine, name: &str) -> bool {
    let (project, global) = match engine {
        Engine::Claude => (
            root.join(".claude/skills"),
            std::env::var_os("CLAUDE_CONFIG_DIR")
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from)
                .or_else(|| home.map(|home| home.join(".claude")))
                .map(|dir| dir.join("skills")),
        ),
        Engine::Codex => (
            root.join(".agents/skills"),
            home.map(|home| home.join(".agents/skills")),
        ),
    };
    std::iter::once(project)
        .chain(global)
        .any(|dir| dir.join(name).join("SKILL.md").is_file())
}

#[cfg(test)]
#[path = "skills/tests/installed.rs"]
mod installed_tests;

#[cfg(test)]
#[path = "skills/tests/worker_protocol.rs"]
mod worker_protocol_tests;

#[cfg(test)]
#[path = "skills/tests/option_voice.rs"]
mod option_voice_tests;

#[cfg(test)]
#[path = "skills/tests/spawn.rs"]
mod spawn_tests;

#[cfg(test)]
#[path = "skills/tests/message.rs"]
mod message_tests;

#[cfg(test)]
#[path = "skills/tests/coordinator.rs"]
mod coordinator_tests;

#[cfg(test)]
#[path = "skills/tests/plain_language.rs"]
mod plain_language_tests;

#[cfg(test)]
#[path = "skills/tests/skill_files.rs"]
mod tests;
