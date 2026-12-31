//! ACCEPTANCE for `pmtui session --restart`: the verb a remote row's `r` is delegated to.
//!
//! Only a real tmux can show the three things that matter and that no fake can: the OLD process is
//! gone, a NEW one is up under the same pane name, and the argv it came back with RESUMES the
//! recorded conversation instead of minting another one. The unit tests in
//! `src/bin/pmtui/tests/session_ops.rs` prove the decisions against a `FakePane`; this proves the
//! command.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::state::{self, ProjectPaths};
use agent_manager::tmux::{self, Driver, TmuxDriver};

use crate::probe::{TmuxSocket, probe_pane_pid, tmux_available, wait_until};

/// The conversation the row already had, so a restart that MINTED one would be visible.
const CID: &str = "11111111-2222-4333-8444-555555555555";

/// The transcript claude would have written for `CID`, in a `CLAUDE_CONFIG_DIR` of this test's
/// own. WITHOUT IT the launch takes the CREATE branch (`--session-id`), because the ghost probe
/// correctly reads "recorded id, no transcript" as a conversation nobody has messaged — and this
/// test is about the RESUME branch. Reading the developer's real `~/.claude` instead made the
/// branch differ per machine while the assertion (`contains(CID)`) passed either way.
fn seed_claude_transcript(config_dir: &Path, root: &Path) {
    let slug: String = root
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let dir = config_dir.join("projects").join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{CID}.jsonl")), "{}\n").unwrap();
}

/// A `claude` that records the argv it was given and then idles, keeping its pane alive. It answers
/// pmtui's `--version` probe like a real one, so the probe is not counted as a launch.
fn stub_engine(dir: &Path, log: &Path) -> std::path::PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let claude = bin.join("claude");
    std::fs::write(
        &claude,
        format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '2.1.351 (Claude Code)'; exit 0; }}\nprintf 'pid=%s %s\\n' \"$$\" \"$*\" >> '{}'\nprintf 'ready\\n'\nexec cat\n",
            log.display()
        ),
    )
    .unwrap();
    crate::test_support::make_executable(&claude);
    bin
}

/// One Standard agent-loop row — a row NOTHING DRIVES, so the restart's launch happens in the
/// command itself rather than in a pmd this test does not run.
fn seed(registry: &Path, root: &Path, id: &str) {
    std::fs::create_dir_all(root).unwrap();
    let paths = ProjectPaths::for_session(root, id);
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    // Written as JSON rather than built: every field of `Config` is `#[serde(default)]`, so the
    // one that matters here is the only one worth stating.
    state::write_text_atomic(&paths.config(), "{\"autonomy\": \"standard\"}\n").unwrap();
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
        conversation_id: Some(CID.to_string()),
        cadence_s: None,
    });
    reg.save(registry).unwrap();
}

#[test]
#[ignore = "acceptance: real pmtui session --restart over tmux"]
fn restart_ends_the_old_pane_and_brings_the_same_conversation_back() {
    if !tmux_available() {
        eprintln!("skipping restart acceptance: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("am-restart");
    let root = dir.path().join("proj");
    let registry = dir.path().join("registry.json");
    let log = dir.path().join("argv.log");
    let bin = stub_engine(dir.path(), &log);
    let claude_home = dir.path().join("claude-home");
    seed(&registry, &root, "alpha");
    seed_claude_transcript(&claude_home, &root);

    let driver = TmuxDriver::with_socket(socket.name());
    let session = tmux::session_name("alpha", &root);

    // FIRST LAUNCH, through the same command, so the pane this test restarts is one the product
    // made rather than one the test faked.
    let first = run_restart(socket.name(), &registry, &bin, &claude_home);
    assert_eq!(first.0, 0, "the first restart failed: {}", first.1);
    assert!(
        wait_until(Duration::from_secs(10), || driver
            .is_alive(&session)
            .unwrap_or(false)),
        "no pane came up: {}",
        first.1
    );
    // WAIT FOR THE FIRST LAUNCH TO BE ON RECORD before restarting it. The pane exists the moment
    // tmux has created it, which is BEFORE the engine inside it has run — and a restart that fast
    // kills the first engine before it writes anything, leaving one line in the log for two
    // launches and a test that fails for its own impatience.
    assert!(
        wait_until(Duration::from_secs(10), || launches(&log) >= 1),
        "the first launch never recorded its argv"
    );
    let before = probe_pane_pid(socket.name(), &session).expect("the first pane's pid");

    eprintln!(
        "---- after first: panes={:?} log={:?}",
        std::process::Command::new("tmux")
            .args([
                "-L",
                socket.name(),
                "list-panes",
                "-a",
                "-F",
                "pid=#{pane_pid} cmd=#{pane_start_command}"
            ])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout)
                .into_owned()
                .chars()
                .take(160)
                .collect::<String>()),
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .chars()
            .take(80)
            .collect::<String>()
    );
    // AND AGAIN: the old process must go and a new one take its place.
    let (code, said) = run_restart(socket.name(), &registry, &bin, &claude_home);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("restarted") && said.contains("started again"),
        "the outcome must say what happened: {said}"
    );
    assert!(
        wait_until(Duration::from_secs(10), || {
            probe_pane_pid(socket.name(), &session).is_some_and(|p| p != before)
        }),
        "the pane kept the old process: {said}"
    );

    // THE SAME CONVERSATION BOTH TIMES. A mint would show a different uuid on the second line,
    // which is the failure that loses a human's chat.
    //
    // Waited for rather than read once: the pane's pid changes the moment tmux has a new pane,
    // which is BEFORE the engine inside it has been exec'd and written its argv.
    eprintln!(
        "---- pane ----\n{}\n---- alive={:?} log={:?}",
        driver.capture_tail(&session, 20).unwrap_or_default(),
        driver.is_alive(&session),
        std::fs::read_to_string(&log).unwrap_or_default()
    );
    assert!(
        wait_until(Duration::from_secs(10), || launches(&log) >= 2),
        "the second launch never recorded its argv: {}",
        std::fs::read_to_string(&log).unwrap_or_default()
    );
    let argv = std::fs::read_to_string(&log).expect("the stub recorded its argv");
    let lines: Vec<&str> = argv.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 2, "two launches expected: {argv}");
    for line in &lines {
        // `--resume <cid>`, not `--session-id <cid>`: both carry the id, so only the FLAG tells a
        // continued conversation from a newly created one with the same name.
        assert!(
            line.contains(&format!("--resume {CID}")),
            "a restart must RESUME the recorded conversation, not create it: {line}"
        );
        assert!(
            !line.contains("--session-id"),
            "the create branch ran, so the human's history was not continued: {line}"
        );
    }
}

/// How many launches the stub engine has recorded.
fn launches(log: &Path) -> usize {
    std::fs::read_to_string(log)
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0)
}

/// `pmtui session --restart` with ONLY what a far host's ssh command would carry.
fn run_restart(socket: &str, registry: &Path, bin: &Path, claude_home: &Path) -> (i32, String) {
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
            "--restart",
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
        // THIS TEST'S OWN claude store, never the developer's: the resume-vs-create probe reads it.
        .env("CLAUDE_CONFIG_DIR", claude_home)
        .output()
        .expect("run pmtui session --restart");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}
