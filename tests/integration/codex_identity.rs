//! THE GATE: a real codex turn must actually write the conversation id.
//!
//! Everything else about this feature is checked against a fixture, and a fixture is exactly what
//! made the first version of it ship broken. The hook was written to match `"thread_id"` — the
//! spelling of the INTERNAL `HookEventAfterAgent` — while the legacy notify payload a `notify`
//! program really receives is re-serialized as `UserNotification` with `rename_all = "kebab-case"`,
//! so the wire key is `"thread-id"`. Unit tests built from the wrong struct agreed with the bug.
//!
//! Only a live engine settles that. This test launches the argv the LAUNCHER builds — never a
//! hand-copy of it — drives one turn, and reads the file.
//!
//! Opt-in, because it spends real tokens: skips cleanly unless `PM_CODEX_IDENTITY` is set AND a
//! real `codex` is on `PATH` AND tmux is available.
//!
//! Run: `ECC_GATEGUARD=off PM_CODEX_IDENTITY=1 cargo test --test integration codex_identity \
//! -- --ignored --nocapture`

use agent_manager::registry::Engine;
use agent_manager::state::{ProjectPaths, codex_identity};
use agent_manager::worker::{Resume, build_standard_command};
use std::time::{Duration, Instant};

/// PER RUN, not per name. A fixed socket let two gates on one machine kill each other's server,
/// and the `Drop` teardown made that worse by killing the shared server even when the launch failed.
fn socket() -> String {
    format!("am-codex-identity-{}", std::process::id())
}
const SESSION: &str = "pm-codex-identity-probe";
/// Codex has to start, trust the directory, take a turn and run the hook. Generous because the
/// failure this test exists to catch is "the file never appears", and a short timeout would report
/// that same symptom for a merely slow model.
const DEADLINE: Duration = Duration::from_secs(180);
/// Codex's own composer placeholder. Its presence is the only honest sign that codex is past
/// startup and any dialog, and will accept keys.
const COMPOSER: &str = "Ask Codex to do anything";
const PROMPT: &str = "reply with the single word ok";
/// A trust or hook-review dialog on the pane blocks this gate and the test MAY NOT answer it, the
/// same rule the product keeps. → docs/DESIGN.md, "Trust boundaries".
const BLOCKED_BY_DIALOG: &str = "If the pane below shows a trust or hook-review dialog, answer it \
                                 once in your own codex and rerun: this test may not answer it.";
const READY: Duration = Duration::from_secs(90);
const TYPED: Duration = Duration::from_secs(10);
/// How long the title turn gets to arrive after the real one. Codex's title thread is short and in
/// the captured run it landed seconds behind, but it is a separate model call and therefore a race.
/// A guarded run pays this in full, which is the price of an assertion that means something.
const SETTLE: Duration = Duration::from_secs(45);

fn enabled() -> bool {
    std::env::var("PM_CODEX_IDENTITY").is_ok() && which("codex") && which("tmux")
}

fn which(bin: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {bin} >/dev/null 2>&1"))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// POSIX single-quoting, local because the crate's own `shq` is private and widening production
/// visibility for a test is the wrong trade. This is a hand-written copy of SHELL QUOTING, not of
/// the launcher's argv — the argv, which is the thing a hand-copy would falsify, still comes from
/// `build_standard_command`. A quoting mistake here cannot pass silently either: codex would fail
/// to start and the assertions below would say so.
fn shq(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

fn tmux(args: &[&str]) -> std::process::Output {
    std::process::Command::new("tmux")
        .args(["-L", &socket()])
        .args(args)
        .output()
        .expect("run tmux")
}

/// `None` when tmux itself failed or the pane came back empty. The distinction matters at every
/// Enter: a capture that silently became `""` classifies as "no dialog", so treating failure as
/// success would FAIL OPEN and press Enter into whatever is really on screen.
fn pane_capture() -> Option<String> {
    let out = tmux(&["capture-pane", "-p", "-t", SESSION, "-S", "-60"]);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    (out.status.success() && !text.trim().is_empty()).then_some(text)
}

fn pane_text() -> String {
    pane_capture().unwrap_or_default()
}

/// Press Enter only once the pane is proven free of a dialog, through the product's OWN classifier
/// rather than a second opinion about what a dialog looks like.
fn submit(nth: u32) {
    let pane = pane_capture().unwrap_or_else(|| {
        panic!("could not read the pane before Enter #{nth}, so a dialog cannot be ruled out")
    });
    assert!(
        agent_manager::tmux::classify_dialog(&pane).is_none(),
        "a dialog opened before Enter #{nth}, and this gate may not answer one. \
         {BLOCKED_BY_DIALOG}\npane:\n{pane}"
    );
    let _ = tmux(&["send-keys", "-t", SESSION, "Enter"]);
}

/// Kills the scratch tmux server however the test leaves — an `assert!` that fires before the
/// explicit teardown otherwise leaks a live codex and a server onto the machine, and the asserts
/// most likely to fire are the two that report a blocked startup.
struct Teardown;

impl Drop for Teardown {
    fn drop(&mut self) {
        let _ = tmux(&["kill-session", "-t", SESSION]);
        let _ = tmux(&["kill-server"]);
    }
}

fn turn_bytes(paths: &ProjectPaths) -> Option<u64> {
    std::fs::metadata(paths.turn_signal()).map(|m| m.len()).ok()
}

fn wait_for(limit: Duration, want: impl Fn(&str) -> bool) -> Option<String> {
    let start = Instant::now();
    loop {
        let pane = pane_text();
        if want(&pane) {
            return Some(pane);
        }
        if start.elapsed() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[test]
#[ignore]
fn a_real_codex_turn_writes_its_conversation_id() {
    if !enabled() {
        eprintln!(
            "skipping real-codex identity gate: set PM_CODEX_IDENTITY=1 with codex and tmux on PATH"
        );
        return;
    }
    let dir = tempfile::tempdir().expect("scratch project");
    let root = dir.path();
    let paths = ProjectPaths::for_session(root, "probe");
    std::fs::create_dir_all(paths.state_dir()).expect("state dir");

    // THE LAUNCHER'S OWN ARGV. Rebuilding the `-c notify=…` override here by hand would repeat the
    // very mistake this test exists to catch: it would encode what I believe the launcher emits.
    let argv = build_standard_command(
        Engine::Codex,
        &Resume::Fresh { session_id: None },
        Some(&paths.turn_signal()),
        None,
    );
    let quoted: Vec<String> = argv.iter().map(|a| shq(a)).collect();

    let _ = tmux(&["kill-session", "-t", SESSION]);
    let _teardown = Teardown;
    let launch = tmux(&[
        "new-session",
        "-d",
        "-s",
        SESSION,
        "-x",
        "120",
        "-y",
        "40",
        "-c",
        &root.to_string_lossy(),
        &quoted.join(" "),
    ]);
    assert!(
        launch.status.success(),
        "launch codex: {}",
        String::from_utf8_lossy(&launch.stderr)
    );

    // One trivial turn. What matters is that a turn ENDS, not what it says, so the prompt needs no
    // tools, no approvals and almost no tokens.
    //
    // Wait for the COMPOSER, never a clock: a fixed sleep typed into whatever was on screen, and on
    // a fresh directory that was codex's trust dialog, which ate the letters while the blind Enter
    // answered it. → docs/decisions.md, "the real-codex gate waits for the composer".
    let ready = wait_for(READY, |pane| pane.contains(COMPOSER));
    assert!(
        ready.is_some(),
        "codex never showed its composer within {READY:?}. {BLOCKED_BY_DIALOG}\npane:\n{}",
        pane_text()
    );
    let _ = tmux(&["send-keys", "-t", SESSION, "-l", "--", PROMPT]);
    assert!(
        wait_for(TYPED, |pane| pane.contains(PROMPT)).is_some(),
        "the prompt never reached codex's composer. {BLOCKED_BY_DIALOG}\npane:\n{}",
        pane_text()
    );
    // Codex needs a second Enter, the same as every production pane write does — and EVERY Enter is
    // rechecked first, because a dialog can open between the draft check and the keystroke. That is
    // the production rule too: `input.lock` is held across the final recheck, the paste and the
    // Enter. Without the recheck this gate could still ANSWER a dialog, which is the fault it was
    // just repaired for.
    submit(1);
    std::thread::sleep(Duration::from_millis(400));
    submit(2);

    let start = Instant::now();
    let mut captured = None;
    while start.elapsed() < DEADLINE {
        if let Some(id) = codex_identity::read(&paths) {
            captured = Some(id);
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    // THEN WAIT FOR THE TITLE TURN, or the next assertion proves nothing. The two threads race, so
    // the id can land first and the title's notify arrive afterwards: a run that reads the byte
    // count immediately scores 1 whether or not the guard works. Measured — with the guard disabled
    // this gate passed on one run and failed on another, purely on that timing. So give the title
    // its window, and fail the moment a second byte appears rather than at the end of it.
    let settle = Instant::now();
    while settle.elapsed() < SETTLE {
        if turn_bytes(&paths).is_some_and(|n| n > 1) {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let pane = pane_text();
    let turns = turn_bytes(&paths);

    let id = captured.unwrap_or_else(|| {
        panic!(
            "codex ran but wrote no conversation id.\n\
             turn-complete bytes: {turns:?}\n\
             Check the payload's key spelling against codex's legacy notify serialization.\n\
             pane:\n{pane}"
        )
    });
    // Re-validated through the same reader pmd and pmtui use, so "the hook wrote something" and
    // "the readers accept it" cannot diverge.
    assert_eq!(
        codex_identity::parse(&id),
        Some(id.as_str()),
        "the captured id must satisfy the contract its readers enforce: {id:?}"
    );
    // EXACTLY ONE. One prompt is one turn, and codex names the conversation on a SECOND thread whose
    // `agent-turn-complete` looks like any other, so an unguarded run reads 2 and records the id of a
    // thread that is not this session. `>= 1` passed either way, which is how this gate once graded
    // the bug as a pass.
    //
    // A BOUNDED CHECK, NOT A PROOF, and do not promote it to one. The two threads race, so a title
    // that lands after `SETTLE` is simply not seen here: measured by a reviewer, a disabled guard
    // whose title arm was delayed 60s left its own marker behind — the title really fired — and this
    // gate still PASSED in 50.67s. What proves the pattern rejects codex's real title payload is the
    // unit test that fires those CAPTURED BYTES. This assertion is the regression net around it.
    // → `docs/review-backlog.md`, the row on instrumenting both notifications.
    assert_eq!(
        turns,
        Some(1),
        "one prompt owes exactly one turn byte; 2 means codex's own title turn was counted: \
         {turns:?}"
    );
    eprintln!("real codex turn captured conversation id {id}");
}
