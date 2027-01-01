//! The real `TmuxDriver`'s own primitives against a real server on a private
//! socket: spawn a step and reap it, launch an interactive session (twice, to prove
//! idempotence), the bare `Ctrl+q` detach binding, and `capture_tail`'s pane target.
//! Nothing above the driver takes part, so a failure here is the shim itself.

use std::process::Command;
use std::time::{Duration, Instant};

use agent_manager::tmux::{
    Driver, Killed, LAUNCH_COMMAND_MAX_BYTES, Observation, TmuxDriver, launch_command, observe,
    session_name,
};

use crate::probe::TmuxSocket;
use crate::probe::tmux_available;

/// Focused coverage of the *real* `TmuxDriver`: spawn a trivial step on a private
/// socket, poll `observe` to `Completed`, and assert the done-signal contents and
/// that the session is gone. Without this, the real driver's spawn/observe/
/// terminate shim is exercised only by the two full-loop tests above.
#[test]
fn tmux_driver_spawns_observes_and_reaps_a_trivial_step() {
    if !tmux_available() {
        eprintln!("skipping tmux_driver focused test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let done = dir.path().join("steps/0.done");
    let log = dir.path().join("steps/0.log");
    let socket = TmuxSocket::new("pm-drv");
    let driver = TmuxDriver::with_socket(socket.name());

    let session = "pmd-drv-0";
    let handle = driver
        .spawn_step(
            session,
            dir.path(),
            &["sh".into(), "-c".into(), "exit 7".into()],
            &done,
            &log,
        )
        .expect("spawn");

    // Poll until the wrapper writes the exit code (bounded).
    let mut obs = Observation::Running;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        obs = observe(&driver, &handle).expect("observe");
        if obs != Observation::Running {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = driver.terminate(session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();

    assert_eq!(
        obs,
        Observation::Completed { exit_code: 7 },
        "real driver should observe the exit code the wrapper recorded"
    );
    let recorded = std::fs::read_to_string(&done).unwrap();
    assert_eq!(
        recorded.trim(),
        "7",
        "done-signal holds the child's exit code"
    );
    assert!(
        !driver.is_alive(session).unwrap(),
        "session should be gone after completion + terminate"
    );
}

/// The interactive path pmtui uses: launch a persistent session (a long-lived
/// `sh` stands in for claude/codex), confirm it's alive and that launching again
/// is idempotent, then reap it. Attach itself needs a real TTY, so this covers
/// everything up to the attach hand-off.
#[test]
fn tmux_driver_launches_and_reaps_an_interactive_session() {
    if !tmux_available() {
        eprintln!("skipping interactive launch test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-int");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("demo", dir.path());

    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");
    assert!(
        driver.is_alive(&session).unwrap(),
        "interactive session should be alive after launch"
    );
    // Idempotent: a second launch on a live session is a no-op, not an error.
    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("relaunch is idempotent");

    let _ = driver.terminate(&session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();
    assert!(
        !driver.is_alive(&session).unwrap_or(true),
        "session should be gone after terminate"
    );
}

/// ACCEPTANCE: the launch budget really launches. A command exactly at
/// `LAUNCH_COMMAND_MAX_BYTES`, run from a working directory about 3 KiB deep under a
/// production-shaped session name, starts under real tmux; one byte more is refused with its
/// size instead of tmux's silent exit 1.
#[test]
#[ignore]
fn a_launch_at_the_command_budget_starts_and_one_byte_more_is_refused() {
    if !tmux_available() {
        eprintln!("skipping launch budget test: tmux not available");
        return;
    }
    // A 3 KiB WORKING DIRECTORY NEEDS A 4 KiB `PATH_MAX`. Linux has one; macOS caps a path at
    // 1024 bytes (`getconf PATH_MAX /`), so `create_dir_all` fails with ENAMETOOLONG long before
    // the depth this test is about. Shrinking the path would leave the test's own name untrue, so
    // it says it cannot run here instead.
    if !crate::probe::deep_paths_available() {
        eprintln!("skipping launch budget test: a 3 KiB path needs PATH_MAX above 1024");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let deep = (0..12).fold(dir.path().to_path_buf(), |path, i| {
        path.join(format!("{i:02}{}", "d".repeat(248)))
    });
    std::fs::create_dir_all(&deep).expect("deep working directory");
    assert!(deep.as_os_str().len() > 3_000);
    let socket = TmuxSocket::new("pm-budget");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("launch-budget-probe", &deep);
    let argv = |filler: usize| -> Vec<String> {
        vec![
            "sh".into(),
            "-c".into(),
            "sleep 30".into(),
            "x".repeat(filler),
        ]
    };
    let filler = LAUNCH_COMMAND_MAX_BYTES - launch_command(&argv(0)).len();
    assert_eq!(
        launch_command(&argv(filler)).len(),
        LAUNCH_COMMAND_MAX_BYTES
    );

    let at_budget = driver.launch_interactive(
        &session,
        &deep,
        &argv(filler),
        &agent_manager::tmux::ManagedEnv::default(),
    );
    let alive = driver.is_alive(&session).unwrap_or(false);
    let _ = driver.terminate(&session);
    let over = driver.launch_interactive(
        &session,
        &deep,
        &argv(filler + 1),
        &agent_manager::tmux::ManagedEnv::default(),
    );
    let _ = Command::new("tmux")
        .args(["-L", socket.name(), "kill-server"])
        .status();

    at_budget.expect("a launch command at the budget must start under real tmux");
    assert!(alive, "the at-budget session did not stay up");
    let error = over.expect_err("one byte over the budget must be refused");
    assert!(error.to_string().contains("after shell quoting"), "{error}");
}

/// Launching an interactive session binds bare `Ctrl+q` to `detach-client` on the
/// private server, so a human pops back to pmtui with one keystroke. Asserts the
/// root-table binding is registered (proving the mechanism; the actual keystroke
/// needs a TTY, which `attach` handles).
#[test]
fn interactive_launch_binds_ctrl_q_to_detach() {
    if !tmux_available() {
        eprintln!("skipping ctrl-q bind test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-cq");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("cq", dir.path());
    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");

    let keys = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .args(["list-keys", "-T", "root"])
        .output()
        .expect("list-keys");
    let out = String::from_utf8_lossy(&keys.stdout);

    let _ = driver.terminate(&session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();

    let bound = out
        .lines()
        .any(|l| l.contains("C-q") && l.contains("detach-client"));
    assert!(
        bound,
        "launch_interactive should bind C-q -> detach-client in the root table; got:\n{out}"
    );
}

/// A DETACHED agent pane is created wider than tmux's 80x24 default, so the dashboard
/// preview fills its panel instead of showing a narrow column (user: *"why isn't it
/// fullscreen?"* → *"Can we do it simple??"*). Proven against a real server because a
/// detached pane's size — the thing `capture-pane` returns — only exists in tmux, never in
/// FakeDriver. Also asserts `window-size` stays `latest`: that is the property that keeps
/// `Enter` (attach) resizing the pane to the human's real terminal, so a fixed create size
/// does not letterbox the session when it is actually opened.
#[test]
fn interactive_launch_sizes_the_pane_wider_than_the_80x24_default() {
    if !tmux_available() {
        eprintln!("skipping pane-size test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-size");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("size", dir.path());
    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");

    let geom = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .args([
            "display-message",
            "-p",
            "-t",
            &session,
            "#{pane_width} #{pane_height} #{window-size}",
        ])
        .output()
        .expect("display-message");
    let out = String::from_utf8_lossy(&geom.stdout).trim().to_string();

    let _ = driver.terminate(&session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();

    let mut fields = out.split_whitespace();
    let width: u16 = fields.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let _height = fields.next();
    let win_size = fields.next().unwrap_or("");
    // The exact inverse of the bug: the pane used to be tmux's 80-wide default, which under-fills
    // a wide preview. `> 80` proves the `-x` flag took effect without hard-coding the tunable
    // default (`PM_AGENT_COLS` can move it).
    assert!(
        width > 80,
        "the agent pane should be created wider than the 80-col default; geometry was: {out:?}"
    );
    assert_eq!(
        win_size, "latest",
        "window-size must stay `latest` so attaching (Enter) still resizes to the real terminal; \
         geometry was: {out:?}"
    );
}

/// `resize_window` reflows a DETACHED pane (proven against a real server — a pane's size
/// only exists in tmux, not in FakeDriver), and `set_window_size_auto` restores `latest`
/// WITHOUT shrinking it. That two-move pattern is what lets pmtui fit the pane to the
/// preview yet still hand a human's `Enter` their FULL terminal: fit sets `manual`, and the
/// attach path flips `latest` back so the attaching client governs.
#[test]
fn resize_window_reflows_the_pane_and_set_auto_restores_latest_without_shrinking() {
    if !tmux_available() {
        eprintln!("skipping resize test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-rz");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("rz", dir.path());
    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");

    // The preview-fit move: reflow the detached pane to a specific size.
    driver.resize_window(&session, 132, 40).expect("resize");
    let after_resize = pane_geom(socket.name(), &session);
    // The pre-attach move: re-enable auto without changing the current size.
    driver.set_window_size_auto(&session).expect("set auto");
    let after_auto = pane_geom(socket.name(), &session);

    let _ = driver.terminate(&session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();

    assert_eq!(
        after_resize,
        ("132".to_string(), "40".to_string(), "manual".to_string()),
        "resize_window should set the pane to 132x40 and (tmux's side effect) flip window-size \
         to manual; got {after_resize:?}"
    );
    assert_eq!(
        after_auto,
        ("132".to_string(), "40".to_string(), "latest".to_string()),
        "set_window_size_auto must re-enable `latest` but KEEP the size, so a later attach \
         resizes to the real terminal rather than this preview size; got {after_auto:?}"
    );
}

/// `clear_history` drops a pane's scrollback while preserving its live frame. A five-row pane
/// is filled with 30 marker lines so a deep capture sees both history and the live rows, then
/// the real driver clears history and the same capture must see only the five live rows.
/// FakeDriver cannot exhibit either side of this contract.
#[test]
fn clear_history_collapses_deep_scrollback_to_one_live_frame() {
    if !tmux_available() {
        eprintln!("skipping clear-history test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-ch");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("ch", dir.path());
    // Start this server without the user's tmux config and pin a nonzero history limit before
    // creating the pane. A private socket still loads ~/.tmux.conf by default, so an operator's
    // `history-limit 0` would otherwise make the premise impossible.
    let bootstrap = "pm-ch-bootstrap";
    assert!(
        Command::new("tmux")
            .args([
                "-L",
                socket.name(),
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                bootstrap,
            ])
            .status()
            .expect("start isolated tmux server")
            .success(),
        "isolated tmux server should start"
    );
    for (option, value) in [("exit-empty", "off"), ("history-limit", "1000")] {
        assert!(
            Command::new("tmux")
                .args(["-L", socket.name(), "set-option", "-g", option, value])
                .status()
                .expect("configure isolated tmux server")
                .success(),
            "tmux should accept {option}={value}"
        );
    }
    assert!(
        Command::new("tmux")
            .args(["-L", socket.name(), "kill-session", "-t", bootstrap])
            .status()
            .expect("remove bootstrap session")
            .success(),
        "bootstrap session should be removable"
    );
    // Wait for the test to establish the five-row pane before printing. The last marker has
    // no newline so all five live rows contain markers after the preceding 25 enter history.
    let script = "while [ ! -f emit ]; do sleep 0.05; done; \
                  n=1; while [ \"$n\" -lt 30 ]; do echo \"CLAUDE_FRAME $n\"; n=$((n + 1)); done; \
                  printf 'CLAUDE_FRAME 30'; exec sleep 3600";
    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into(), "-c".into(), script.into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");

    driver.resize_window(&session, 70, 5).expect("resize");
    std::fs::write(dir.path().join("emit"), "").expect("release emitter");
    let started = Instant::now();
    let mut stacked = 0;
    while started.elapsed() < Duration::from_secs(5) {
        stacked = frame_count(socket.name(), &session);
        if stacked == 30 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    driver.clear_history(&session).expect("clear");
    let after_clear = frame_count(socket.name(), &session);

    let _ = driver.terminate(&session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();

    assert_eq!(
        stacked, 30,
        "the emitter should finish all 30 marker lines before history is cleared"
    );
    assert_eq!(
        after_clear, 5,
        "clear_history must collapse the deep capture to exactly the one live 5-line frame, \
         got {after_clear}"
    );
}

/// Two facts the preview's scroll relies on, neither of which FakeDriver can exhibit (both are
/// about a REAL pane's scrollback):
///
///  1. DEPTH controls how far back you can see. A shallow capture cannot reach the top of a long
///     history; a deep one can. That is why the preview's capture depth FOLLOWS the scroll —
///     user: *"user should be able to scroll all the way to the top"*.
///  2. `resize_window` PRESERVES that scrollback. That is why fitting the pane to the preview must
///     NOT `clear_history` on every fit — user: *"i cannot scroll in main panel or after enter the
///     session"*. (The contrast — `clear_history` DROPS it — is
///     `clear_history_collapses_deep_scrollback_to_one_live_frame`.)
#[test]
fn scrollback_depth_reaches_the_top_and_survives_a_resize() {
    if !tmux_available() {
        eprintln!("skipping scrollback test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-sb");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("sb", dir.path());
    // Print 250 uniquely-marked lines into the normal buffer (they scroll into history), then idle.
    let script = "i=1; while [ $i -le 250 ]; do echo LINE_$i; i=$((i+1)); done; \
                  while :; do sleep 0.2; done";
    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".into(), "-c".into(), script.into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");
    std::thread::sleep(Duration::from_millis(500));

    // Does a capture of the given DEPTH contain `needle` as a whole line?
    let has = |depth: usize, needle: &str| -> bool {
        driver
            .capture_tail(&session, depth)
            .unwrap_or_default()
            .lines()
            .any(|l| l.trim() == needle)
    };

    // (1) A shallow capture (like following the tail) cannot reach the top; a deep one reaches both
    //     the top and the tail — the whole premise of scroll-to-top.
    let shallow_reaches_top = has(30, "LINE_1");
    let deep_reaches_top = has(400, "LINE_1");
    let deep_reaches_tail = has(400, "LINE_250");
    // (2) A resize must PRESERVE the scrollback, so a deep capture STILL reaches the top afterwards.
    driver.resize_window(&session, 70, 20).expect("resize");
    std::thread::sleep(Duration::from_millis(300));
    let top_survives_resize = has(400, "LINE_1");

    let _ = driver.terminate(&session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();

    assert!(
        !shallow_reaches_top,
        "a shallow capture must NOT reach the top of a 250-line history"
    );
    assert!(
        deep_reaches_top && deep_reaches_tail,
        "a deep capture must reach BOTH the top (LINE_1) and the tail (LINE_250) — the premise of \
         scrolling all the way to the top"
    );
    assert!(
        top_survives_resize,
        "resize_window must PRESERVE scrollback (LINE_1 still reachable); otherwise fitting the \
         pane to the preview would silently kill the scroll"
    );
}

/// How many `CLAUDE_FRAME` marker lines a DEEP capture (`-S -600`, as the preview does) pulls
/// from the session's pane — the count that is > one frame when stale frames have stacked.
fn frame_count(socket: &str, session: &str) -> usize {
    let out = Command::new("tmux")
        .arg("-L")
        .arg(socket)
        .args(["capture-pane", "-p", "-S", "-600", "-t"])
        .arg(format!("={session}:"))
        .output()
        .expect("capture-pane");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains("CLAUDE_FRAME"))
        .count()
}

/// The `(pane_width, pane_height, window-size)` of a session, as strings — the geometry
/// the resize tests assert on.
fn pane_geom(socket: &str, session: &str) -> (String, String, String) {
    let out = Command::new("tmux")
        .arg("-L")
        .arg(socket)
        .args([
            "display-message",
            "-p",
            "-t",
            session,
            "#{pane_width} #{pane_height} #{window-size}",
        ])
        .output()
        .expect("display-message");
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let mut f = s.split_whitespace();
    (
        f.next().unwrap_or("").to_string(),
        f.next().unwrap_or("").to_string(),
        f.next().unwrap_or("").to_string(),
    )
}

/// `capture_tail` against a real pane — exercises the `=name:` exact pane target
/// (a bare `=name` is rejected by capture-pane) and confirms it reads pane text.
#[test]
fn tmux_driver_capture_tail_reads_pane_text() {
    if !tmux_available() {
        eprintln!("skipping capture_tail test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-cap");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = "pmi-cap";
    driver
        .launch_interactive(
            session,
            dir.path(),
            &[
                "sh".into(),
                "-c".into(),
                "echo CAP_MARKER_42; sleep 300".into(),
            ],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("launch");

    let mut tail = String::new();
    for _ in 0..50 {
        tail = driver.capture_tail(session, 20).unwrap_or_default();
        if tail.contains("CAP_MARKER_42") {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = driver.terminate(session);
    let _ = Command::new("tmux")
        .arg("-L")
        .arg(socket.name())
        .arg("kill-server")
        .status();
    assert!(
        tail.contains("CAP_MARKER_42"),
        "capture_tail should read the pane, got {tail:?}"
    );
}

#[test]
fn reap_owned_sessions_kills_only_transient_consults_and_preserves_the_project_terminal() {
    if !tmux_available() {
        eprintln!("skipping reap test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-reap");
    let driver = TmuxDriver::with_socket(socket.name());

    for name in ["pm-bot-aaaa1111", "pmsup-bot-1", "some-unrelated"] {
        driver
            .launch_interactive(
                name,
                dir.path(),
                &["sh".into(), "-c".into(), "sleep 600".into()],
                &agent_manager::tmux::ManagedEnv::default(),
            )
            .expect("launch");
    }
    assert!(driver.is_alive("pm-bot-aaaa1111").unwrap());

    let reaped = agent_manager::daemon::reap_owned_sessions(&driver);
    assert_eq!(
        reaped, 1,
        "exactly the transient supervisor session was reaped"
    );
    assert!(
        !driver.is_alive("pmsup-bot-1").unwrap(),
        "the transient consult is gone"
    );
    assert!(
        driver.is_alive("pm-bot-aaaa1111").unwrap(),
        "the project terminal survives because pmd is only its driver"
    );
    assert!(
        driver.is_alive("some-unrelated").unwrap(),
        "unrelated sessions survive"
    );
}

/// THE LAUNCH REPORTS ITS OWN SERVER, and `observe_server` later agrees with it.
///
/// `spawn_step` takes the identity from `new-session -P -F` rather than from a query afterwards, so a
/// test of `display-message` proves nothing about it: they are DIFFERENT invocations, and only this
/// one runs at the moment the launch happens. An independent review pointed out that nothing covered
/// it. The two values must agree, because the whole comparison is one against the other.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_launch_reports_the_same_server_a_later_observation_names() {
    if !tmux_available() {
        eprintln!("skipping launch-identity test: tmux not available");
        return;
    }
    use agent_manager::tmux::ServerAnswer;
    let socket = TmuxSocket::new("pm-launch-id");
    let agent = TmuxDriver::with_socket(socket.name());
    let dir = tempfile::tempdir().expect("tempdir");

    let handle = agent
        .spawn_step(
            "pm-launch-identity",
            dir.path(),
            &["sleep".to_string(), "300".to_string()],
            &dir.path().join("steps").join("job.done"),
            &dir.path().join("steps").join("job.log"),
        )
        .expect("the launch runs");
    let reported = handle
        .server
        .expect("the new-session that made it named its server");
    assert!(
        reported.split(':').count() == 2
            && reported.split(':').all(|part| part.parse::<u64>().is_ok()),
        "<pid>:<start_time>, both numbers: {reported}"
    );

    let ServerAnswer::Answered {
        identity: Some(observed),
        present,
    } = agent
        .observe_server("pm-launch-identity")
        .expect("answered")
    else {
        panic!("the server it launched on answers about it");
    };
    assert!(present, "and has the session the launch just made");
    assert_eq!(
        observed, reported,
        "the launch and a later observation name the SAME server, which is what makes comparing them \
         mean anything"
    );
}

/// A SOCKET PATH IS AN ADDRESS, AND `observe_server` NAMES THE PROCESS BEHIND IT.
///
/// `pmtui-codex` moved a live private socket away and started a NEW server at its former path; the
/// replacement truthfully reported the child absent while the ORIGINAL still held that pane. Both
/// answers are honest about their own server, so nothing short of an identity tells them apart.
///
/// Measured rather than asserted from the source: that `#{start_time}` is the SERVER'S and not a
/// session's, that both facts come back from ONE connection, and that the identity survives a live
/// but EMPTY server — which is the case `list-sessions` alone cannot carry, because there it exits 0
/// with zero lines. → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn observe_server_names_the_process_behind_the_socket() {
    if !tmux_available() {
        eprintln!("skipping observe_server test: tmux not available");
        return;
    }
    use agent_manager::tmux::ServerAnswer;
    let socket = TmuxSocket::new("pm-ident");
    let agent = TmuxDriver::with_socket(socket.name());

    assert_eq!(
        agent.observe_server("here").unwrap(),
        ServerAnswer::Unasked,
        "a socket with no server names nobody"
    );
    // THE DISTINCTION `is_alive` CANNOT MAKE: did anyone answer? `has-session` exits non-zero both
    // for a session a live server does not have and for a socket no server is on, so the exit code
    // alone turns silence into "no". Measured here rather than asserted from the source, because
    // the classifier reads tmux's own wording and that is tmux's to change.
    //
    // THIS CONTRAST MOVED HERE FROM `liveness_separates_a_servers_no_from_no_server_at_all`, which
    // was deleted with `Driver::liveness`. The code that carried the measurement went; the
    // measurement is the reason the identity-bearing probe exists, so it did not.
    // → `docs/decisions.md`, "a server that did not answer has not said no".
    assert!(
        !agent.is_alive("here").unwrap(),
        "and `is_alive` reports it as not alive, exactly as it does for a server that looked"
    );

    Command::new("tmux")
        .args(["-L", socket.name(), "new-session", "-d", "-s", "here"])
        .arg("sleep")
        .arg("300")
        .status()
        .expect("start a server");
    Command::new("tmux")
        .args(["-L", socket.name(), "set-option", "-g", "exit-empty", "off"])
        .status()
        .expect("keep the server alive when empty");

    let first = agent.observe_server("here").unwrap();
    let ServerAnswer::Answered {
        identity: Some(original),
        present,
    } = first.clone()
    else {
        panic!("a live server names itself and finds its own session: {first:?}");
    };
    assert!(present, "the target it does have");
    assert!(
        original.split(':').count() == 2 && original.split(':').all(|part| !part.is_empty()),
        "<pid>:<start_time>, both populated: {original}"
    );
    // AND THE OTHER HALF OF THE CONTRAST, from the same deleted test: a LIVE server that looked and
    // did not find it. `is_alive` says exactly what it said for the socket with no server at all —
    // `false` — while `observe_server` separates them, which is the whole point.
    let ServerAnswer::Answered {
        identity: Some(about_ghost),
        present: ghost_present,
    } = agent.observe_server("pm-ghost").unwrap()
    else {
        panic!("a live server answers about a session it does not have");
    };
    assert!(!ghost_present, "it does not have that one");
    assert_eq!(
        about_ghost, original,
        "and it is the same server answering, which is what makes the absence this server's"
    );
    assert!(
        !agent.is_alive("pm-ghost").unwrap(),
        "`is_alive` cannot tell this apart from the no-server case above"
    );

    // THE IDENTITY IS THE SERVER'S, NOT THE SESSION'S. A second session created later reports the
    // same pair, which is what makes it usable as an incarnation at all.
    Command::new("tmux")
        .args(["-L", socket.name(), "new-session", "-d", "-s", "sibling"])
        .arg("sleep")
        .arg("300")
        .status()
        .expect("a second session");
    let ServerAnswer::Answered {
        identity: Some(with_sibling),
        ..
    } = agent.observe_server("sibling").unwrap()
    else {
        panic!("still answering");
    };
    assert_eq!(
        with_sibling, original,
        "a session created later does not change who the server is"
    );

    // AND IT SURVIVES AN EMPTY SERVER, where a per-row format would carry nothing at all.
    for name in ["here", "sibling"] {
        Command::new("tmux")
            .args(["-L", socket.name(), "kill-session", "-t"])
            .arg(format!("={name}"))
            .status()
            .expect("empty it");
    }
    assert_eq!(
        agent.observe_server("here").unwrap(),
        ServerAnswer::Answered {
            identity: Some(original.clone()),
            present: false,
        },
        "an empty server still names itself, and has no sessions"
    );

    // A DIFFERENT SERVER AT THE SAME ADDRESS answers just as truthfully, under another identity.
    // This is the whole point: the address did not change, and the process did.
    crate::probe::kill_server_and_socket(socket.name());
    Command::new("tmux")
        .args(["-L", socket.name(), "new-session", "-d", "-s", "stranger"])
        .arg("sleep")
        .arg("300")
        .status()
        .expect("a replacement at the same address");
    let ServerAnswer::Answered {
        identity: Some(replacement),
        present,
    } = agent.observe_server("here").unwrap()
    else {
        panic!("the replacement answers");
    };
    assert!(!present, "and it does not have the original's session");
    assert_ne!(
        replacement, original,
        "but it is a DIFFERENT process, which is the only thing that says so"
    );
}

/// THE THREE `Killed` VARIANTS AGAINST REAL TMUX STDERR, which is the only place the
/// mapping is decided: `terminate` classifies by matching the text tmux prints, and a
/// unit test can only assert the predicates it feeds itself. Measured here instead.
/// → `docs/decisions.md`, "a kill nobody answered is not a kill".
#[test]
fn terminate_separates_a_kill_from_an_absence_from_a_silence() {
    if !tmux_available() {
        eprintln!("skipping terminate classification test: tmux not available");
        return;
    }
    let socket = TmuxSocket::new("pm-kill");
    let driver = TmuxDriver::with_socket(socket.name());

    // A SECOND session keeps the server up after the first is killed. Without it the
    // server exits with its last pane and the absence case becomes the silence case.
    for name in ["pm-kill-target", "pm-kill-keeper"] {
        Command::new("tmux")
            .args(["-L", socket.name(), "new-session", "-d", "-s", name])
            .args(["sleep", "300"])
            .status()
            .expect("a real session to kill");
    }

    assert_eq!(
        driver.terminate("pm-kill-target").expect("a live kill"),
        Killed::Confirmed,
        "killing a session that exists is the only CONFIRMED kill"
    );
    assert_eq!(
        driver.terminate("pm-kill-target").expect("a second kill"),
        Killed::AlreadyGone,
        "and the same kill again is an absence that NAMES the target"
    );

    // A socket no server ever listened on. tmux answers `no server running on <path>`,
    // which names no session, so nothing about this address settles a kill.
    let silent = TmuxSocket::new("pm-kill-silent");
    let unreachable = TmuxDriver::with_socket(silent.name());
    let answer = unreachable.terminate("pm-kill-target").expect(
        "a connection failure is NOT an Err: `terminate` is idempotent for a host whose tmux is down",
    );
    assert!(
        matches!(answer, Killed::Unconfirmed { .. }),
        "silence is unconfirmed, not an absence: {answer:?}"
    );
    assert!(
        !answer.kill_is_settled(),
        "and that is what a destructive caller reads"
    );
    assert!(
        driver
            .terminate("pm-kill-keeper")
            .expect("teardown")
            .kill_is_settled(),
        "the keeper is killed last, so the server outlives the cases above"
    );
}

/// THE KILL AND THE TEST THAT GUARDS IT, IN ONE CONNECTION, against real tmux — the only witness
/// for any of it. `terminate` is a SECOND connection to an ADDRESS, so the server it reaches need
/// not be the one an observation cleared, and its stderr carries no `#{pid}` to tell.
///
/// WHAT MAKES THIS A TEST AND NOT A DEMONSTRATION: a wrong `start_time` exits **0**, so a bound kill
/// that trusted the exit code would report a confirmed kill of a pane it never touched. The target is
/// asserted ALIVE after that refusal. Measured on 3.6a here and independently by `pmtui-codex`.
/// → `docs/decisions.md`, "a kill reaches the server the probe cleared".
#[test]
fn terminate_bound_kills_only_the_server_it_identified() {
    use agent_manager::tmux::ServerAnswer;

    if !tmux_available() {
        eprintln!("skipping bound-kill test: tmux not available");
        return;
    }
    let socket = TmuxSocket::new("pm-bind");
    let driver = TmuxDriver::with_socket(socket.name());

    // A KEEPER holds the server up, so an absence stays an absence instead of becoming the
    // silence case when the server exits with its last pane.
    for name in ["pm-bind-target", "pm-bind-stop", "pm-bind-keeper"] {
        Command::new("tmux")
            .args(["-L", socket.name(), "new-session", "-d", "-s", name])
            .args(["sleep", "300"])
            .status()
            .expect("a real session to kill");
    }
    let ServerAnswer::Answered {
        identity: Some(server),
        ..
    } = driver.observe_server("pm-bind-target").unwrap()
    else {
        panic!("the server names itself, which is what the kill is bound to");
    };
    let (pid, start) = server.split_once(':').expect("<pid>:<start_time>");
    let stranger = format!("{pid}:{}", start.parse::<u64>().unwrap() + 1);

    let answer = driver
        .terminate_bound("pm-bind-target", Some(&stranger))
        .expect("a mismatch is not an Err — nothing failed, nothing was killed");
    assert!(
        matches!(answer, Killed::Unconfirmed { .. }),
        "a kill bound to another incarnation proves nothing: {answer:?}"
    );
    assert!(
        driver.is_alive("pm-bind-target").unwrap(),
        "AND THE TARGET IS STILL ALIVE, which the exit code alone would have denied"
    );
    // The same refusal for the SIGNAL: the pane pid comes from the bound read, so a stranger hands
    // out no pid at all and `sleep 300` keeps running.
    driver
        .request_stop_bound("pm-bind-stop", Some(&stranger))
        .expect_err("a stop bound to another incarnation refuses");
    assert!(
        driver.is_alive("pm-bind-stop").unwrap(),
        "and nothing in that pane's process group was signalled"
    );
    // AN IDENTITY THAT IS NOT TWO NUMBERS BINDS TO NOTHING, so neither mutation is even attempted.
    let answer = driver
        .terminate_bound("pm-bind-target", Some("not-two-numbers"))
        .expect("an unusable identity is a refusal, not an error");
    assert!(
        !answer.kill_is_settled(),
        "an identity that cannot be read proves no kill: {answer:?}"
    );
    driver
        .request_stop_bound("pm-bind-stop", Some("not-two-numbers"))
        .expect_err("and the signal refuses it too");
    assert!(
        driver.is_alive("pm-bind-target").unwrap() && driver.is_alive("pm-bind-stop").unwrap(),
        "with both panes untouched"
    );

    assert_eq!(
        driver
            .terminate_bound("pm-bind-target", Some(&server))
            .expect("the launch's own server"),
        Killed::Confirmed,
        "the expected server executes the kill and says so"
    );
    assert!(!driver.is_alive("pm-bind-target").unwrap());
    assert_eq!(
        driver
            .terminate_bound("pm-bind-target", Some(&server))
            .expect("a second kill"),
        Killed::AlreadyGone,
        "and the SAME server reporting the target absent is this launch's own absence"
    );
    // NOTHING RECORDED, NOTHING BOUND: a chat child passes `None` and gets the unbound calls, which
    // is the behaviour it had before any of this existed.
    assert_eq!(
        driver
            .terminate_bound("pm-bind-target", None)
            .expect("the unbound path"),
        Killed::AlreadyGone,
        "`None` is `terminate` itself, wording and all"
    );
    driver
        .request_stop_bound("pm-bind-target", None)
        .expect("and the unbound stop");
    // A BOUND READ THAT FINDS NO PANE IS NOT A FAILURE. Measured on 3.6a: the expected server prints
    // its marker and renders `#{pane_pid}` EMPTY, which is the outcome a stop request wanted.
    driver
        .request_stop_bound("pm-bind-target", Some(&server))
        .expect("no pane on the expected server means nothing to stop");

    // A socket no server ever listened on: no marker either way, so nothing is settled.
    let silent = TmuxSocket::new("pm-bind-silent");
    let answer = TmuxDriver::with_socket(silent.name())
        .terminate_bound("pm-bind-target", Some(&server))
        .expect("silence is idempotent, as `terminate`'s contract requires");
    assert!(
        !answer.kill_is_settled(),
        "silence binds to nothing: {answer:?}"
    );

    driver
        .request_stop_bound("pm-bind-stop", Some(&server))
        .expect("the expected server hands out the pane pid");
    assert!(
        driver
            .terminate_bound("pm-bind-keeper", Some(&server))
            .expect("teardown")
            .kill_is_settled()
    );
}

/// THE FOURTH THING A REAL SERVER ANSWERS: nothing at all about the target. Measured on 3.6a — a
/// server that is UP WITH ZERO SESSIONS answers `kill-session -t <absent>` with exit 1 and
/// `no current target`, which names no session and so matches no absence predicate. `terminate` used
/// to `bail!` on it, and `session_ops::remove` then refused with "its terminal could not be stopped"
/// for a row whose terminal demonstrably does not exist.
///
/// Real tmux is the only witness for this: the wording, the exit code, and the fact that the SAME
/// empty server still answers `display-message -p` while `list-sessions` exits 0 with zero lines, are
/// all tmux's behaviour. A fake can assert none of them.
/// → `docs/decisions.md`, "a live but empty server is not a failed kill".
#[test]
fn a_live_but_empty_server_is_not_a_failed_kill() {
    use agent_manager::tmux::ServerAnswer;

    if !tmux_available() {
        eprintln!("skipping empty-server kill test: tmux not available");
        return;
    }
    let socket = TmuxSocket::new("pm-kill-empty");
    let driver = TmuxDriver::with_socket(socket.name());

    Command::new("tmux")
        .args(["-L", socket.name(), "new-session", "-d", "-s", "pm-seed"])
        .args(["sleep", "300"])
        .status()
        .expect("a session to start the server with");
    // `exit-empty off` is what leaves a server up with nothing on it. By default tmux exits with its
    // last session, which turns this into the silence case and proves nothing.
    Command::new("tmux")
        .args(["-L", socket.name(), "set-option", "-s", "exit-empty", "off"])
        .status()
        .expect("a server that outlives its sessions");
    assert_eq!(
        driver.terminate("pm-seed").expect("a live kill"),
        Killed::Confirmed
    );

    // The premise, asserted rather than assumed: a server answers here, and it has no sessions.
    let ServerAnswer::Answered {
        identity: Some(server),
        present,
    } = driver.observe_server("pm-absent-here").unwrap()
    else {
        panic!("a live but empty server still answers and still names itself");
    };
    assert!(!present, "and it holds no session of that name");

    let answer = driver
        .terminate("pm-absent-here")
        .expect("a server that answered and has no such session is not a failure to stop one");
    assert_eq!(
        answer,
        Killed::AlreadyGone,
        "the listing settles what the diagnostic could not: {answer:?}"
    );
    assert!(
        answer.kill_is_settled(),
        "which is what `session_ops::remove` reads before it will retire the row"
    );
    // AND THE BOUND KILL KEEPS THE SAME ARM, with the identity checked rather than assumed.
    // Measured on 3.6a: the true branch prints its marker and the kill then says `no current
    // target` — a wording that names no session and matches no absence predicate at all, which is
    // exactly why `classify_bound_kill` reads the MARKERS and not the stderr.
    assert_eq!(
        driver
            .terminate_bound("pm-absent-here", Some(&server))
            .expect("the same server, now asked for a bound kill"),
        Killed::AlreadyGone,
        "an empty server is not a failed kill on the bound path either"
    );
}

/// ACCEPTANCE: REAL TMUX REPORTS A SESSION'S ACTIVITY, and the driver parses it.
///
/// A row's age is the newer of this and the ledger. The ledger alone left a session pmd had never
/// driven with no age at all, beside a terminal that had moved seconds ago. A fake can prove the
/// wiring; only a real server proves the format string and the parse.
/// → `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".
#[test]
#[ignore]
fn real_tmux_reports_when_each_session_last_moved() {
    if !tmux_available() {
        eprintln!("skipping session activity test: tmux not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let socket = TmuxSocket::new("pm-activity");
    let driver = TmuxDriver::with_socket(socket.name());
    let session = session_name("activity-probe", dir.path());
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    driver
        .launch_interactive(
            &session,
            dir.path(),
            &["sh".to_string(), "-c".to_string(), "sleep 30".to_string()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .expect("a session starts");

    let seen = driver.session_activity();
    let at = seen
        .get(&session)
        .copied()
        .unwrap_or_else(|| panic!("no activity for {session}; map held {:?}", seen.keys()));
    // A PLAUSIBLE INSTANT, not an exact one: the assertion is that tmux answered with a real
    // timestamp this driver parsed, which a 0 or a garbled line would both fail.
    assert!(
        at >= before - 5 && at <= before + 120,
        "activity {at} is not near {before}"
    );
    // AND THE MAP IS KEYED BY SESSION, so an absent one reads as no answer rather than as zero.
    assert!(
        !seen.contains_key("pm-not-a-session"),
        "an absent session must not appear"
    );
}
