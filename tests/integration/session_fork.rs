//! ACCEPTANCE for `pmtui session --fork`: the verb a remote row's `f` is delegated to.
//!
//! A fork is the most delicate action in the product and the one a fake driver can say least
//! about: it reads the SOURCE'S LIVE PANE under that session's input lock, launches a child that
//! copies the history, and refuses to publish the child's row until the child has reported a
//! conversation of its OWN. Only a real tmux can show that the child came up, that its row was
//! promoted with the id the child reported — not the source's — and that the source was left
//! alone.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::state::{self, ProjectPaths};
use agent_manager::tmux::{self, Driver, TmuxDriver};

use crate::probe::{TmuxSocket, tmux_available, wait_until};

/// The source's conversation, which the fork must `--resume … --fork-session`.
const SOURCE_CID: &str = "11111111-2222-4333-8444-555555555555";
/// What the CHILD reports as its own. A fork that published the source's id instead would mean two
/// rows driving one conversation.
const CHILD_CID: &str = "99999999-8888-4777-8666-555555555555";

/// A `claude` that records its argv, plays the `SessionStart` hook a fork child's settings ask for
/// (by writing the child's own id where the driver reads it), and then idles at a prompt.
///
/// The hook is SIMULATED rather than executed: the sink always lives at
/// `<child state dir>/.daemon/fork-conversation-id`, and only the CHILD's directory has `fork` in
/// its name, so the glob cannot write into the source's.
///
/// What that leaves unproven, stated so nobody reads more into this test than it shows: that a
/// REAL claude runs the `SessionStart` hook it is handed. The hook's content is pinned by
/// `src/worker/tests/fork.rs`, this test asserts the launch really carried it (below), and only a
/// live engine can close the last step.
fn stub_engine(dir: &Path, log: &Path) -> std::path::PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let claude = bin.join("claude");
    std::fs::write(
        &claude,
        format!(
            "#!/bin/sh\n\
             printf '%s\\n' \"$*\" >> '{log}'\n\
             case \"$*\" in\n\
             *--fork-session*)\n\
             for d in .project-state/sessions/*fork*/.daemon; do\n\
             [ -d \"$d\" ] && printf '{CHILD_CID}' > \"$d/fork-conversation-id\"\n\
             done\n\
             ;;\n\
             esac\n\
             printf '> \\n'\n\
             exec cat\n",
            log = log.display(),
        ),
    )
    .unwrap();
    crate::test_support::make_executable(&claude);
    bin
}

/// The transcript claude would have written for `SOURCE_CID`, in a CLAUDE_CONFIG_DIR of this
/// test's own. Without it the fork REFUSES — correctly: a recorded id with no transcript is a
/// conversation nobody has messaged, and `--resume` of one opens an empty session.
fn seed_claude_transcript(config_dir: &Path, root: &Path) {
    // The same cwd encoding claude uses, asserted by `claude_project_slug`'s own unit test.
    let slug: String = root
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let dir = config_dir.join("projects").join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{SOURCE_CID}.jsonl")), "{}\n").unwrap();
}

/// One Standard agent-loop row with a conversation already recorded, and a seeded goal so the
/// child inherits something to check.
fn seed(registry: &Path, root: &Path, id: &str) {
    std::fs::create_dir_all(root).unwrap();
    let paths = ProjectPaths::for_session(root, id);
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    state::write_text_atomic(&paths.config(), "{\"autonomy\": \"standard\"}\n").unwrap();
    state::write_text_atomic(&paths.brief(), "keep the lights on\n").unwrap();
    let mut reg = Registry::default();
    reg.projects.push(ProjectEntry {
        instance_id: None,
        id: id.to_string(),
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
        conversation_id: Some(SOURCE_CID.to_string()),
        cadence_s: None,
    });
    reg.save(registry).unwrap();
}

#[test]
#[ignore = "acceptance: real pmtui session --fork over tmux"]
fn fork_branches_the_source_and_publishes_the_childs_own_conversation() {
    if !tmux_available() {
        eprintln!("skipping fork acceptance: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("am-fork");
    let root = dir.path().join("proj");
    let registry = dir.path().join("registry.json");
    let log = dir.path().join("argv.log");
    let bin = stub_engine(dir.path(), &log);
    let claude_home = dir.path().join("claude-home");
    seed(&registry, &root, "alpha");
    seed_claude_transcript(&claude_home, &root);

    let driver = TmuxDriver::with_socket(socket.name());
    let source_session = tmux::session_name("alpha", &root);

    // THE SOURCE MUST BE UP AND IDLE, which is what a fork reads. Started through `--restart`, so
    // the pane is one the product made.
    let (code, said) = run(socket.name(), &registry, &bin, "--restart", &claude_home);
    assert_eq!(code, 0, "{said}");
    assert!(
        wait_until(Duration::from_secs(10), || driver
            .capture_tail(&source_session, 10)
            .is_ok_and(|t| t.contains('>'))),
        "the source never reached its prompt: {}",
        driver.capture_tail(&source_session, 20).unwrap_or_default()
    );

    let (code, said) = run(socket.name(), &registry, &bin, "--fork", &claude_home);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("forked") && said.contains("into alpha-fork"),
        "the outcome must name the child it created: {said}"
    );

    // THE CHILD'S ROW IS PUBLISHED with the id the CHILD reported, enabled, and with its lineage
    // recorded. Its conversation must NOT be the source's.
    let reg = Registry::load(&registry).unwrap();
    assert_eq!(reg.projects.len(), 2, "one child was added");
    let child = reg
        .projects
        .iter()
        .find(|p| p.id != "alpha")
        .expect("the child row");
    assert!(child.id.starts_with("alpha-fork"), "{}", child.id);
    assert_eq!(child.forked_from.as_deref(), Some("alpha"));
    assert!(child.enabled, "a published fork is enabled");
    assert_eq!(
        child.conversation_id.as_deref(),
        Some(CHILD_CID),
        "the child must own the conversation IT reported, not the source's"
    );

    // AND THE CHILD IS RUNNING, launched as a fork of the source's conversation.
    let child_session = tmux::session_name(&child.id, &root);
    assert!(
        driver.is_alive(&child_session).unwrap_or(false),
        "the child's terminal is not up"
    );
    let argv = std::fs::read_to_string(&log).unwrap();
    let child_launch = argv
        .lines()
        .find(|l| l.contains("--fork-session"))
        .unwrap_or_else(|| panic!("no fork launch recorded: {argv}"));
    assert!(
        child_launch.contains(SOURCE_CID),
        "the child was not launched as a fork of the source's conversation: {child_launch}"
    );
    // AND IT REALLY CARRIED THE HOOK that asks the engine to report its own id, pointed at THIS
    // child's sink. Without this the stub's simulation would pass over a launch that never asked.
    let sink = ProjectPaths::for_session(&root, &child.id)
        .daemon_dir()
        .join("fork-conversation-id");
    assert!(
        child_launch.contains("SessionStart") && child_launch.contains(&*sink.to_string_lossy()),
        "the fork launch did not ask the engine to report its identity here ({}): {child_launch}",
        sink.display()
    );

    // THE SOURCE IS UNTOUCHED: same row, same conversation, same pane.
    let source = reg.projects.iter().find(|p| p.id == "alpha").unwrap();
    assert_eq!(source.conversation_id.as_deref(), Some(SOURCE_CID));
    assert!(source.forked_from.is_none());
    assert!(
        driver.is_alive(&source_session).unwrap_or(false),
        "the source's terminal was disturbed"
    );
    // The child inherited the goal rather than starting blank.
    let child_paths = ProjectPaths::for_session(&root, &child.id);
    assert_eq!(
        std::fs::read_to_string(child_paths.brief()).unwrap_or_default(),
        "keep the lights on\n"
    );
}

/// `pmtui session <verb>` with ONLY what a far host's ssh command would carry.
fn run(socket: &str, registry: &Path, bin: &Path, verb: &str, claude_home: &Path) -> (i32, String) {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_pmtui"))
        .args([
            "session",
            "--id",
            "alpha",
            verb,
            "--registry",
            registry.to_str().unwrap(),
            "--socket",
            socket,
        ])
        .env_clear()
        .env("PATH", path)
        // A PANE'S PATH IS ITS SHELL'S. tmux runs a pane command through `$SHELL -c`, and zsh
        // sources `~/.zshenv` on EVERY invocation — so a developer rc that prepends to `PATH`
        // puts the real engine in front of the stub this test just wrote, whatever `PATH` says
        // here. `env_clear` drops the outer `SHELL`, so tmux would fall back to the passwd
        // shell. `/bin/sh` sources nothing. → `docs/decisions.md`, "a pane's PATH is its
        // shell's, not the server's".
        .env("SHELL", "/bin/sh")
        .env("HOME", std::env::var("HOME").unwrap_or_default())
        // THIS TEST'S OWN claude store, never the developer's: the fork's ghost probe reads it.
        .env("CLAUDE_CONFIG_DIR", claude_home)
        .output()
        .expect("run pmtui session");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}
