//! Acceptance: after a foreground child has had the real terminal, the dashboard's next frame is
//! CLEAN.
//!
//! This is the one claim in the terminal-handoff path that only a terminal can settle. The unit
//! test beside `session::took_the_terminal` proves the flag is armed and consumed; it says nothing
//! about the screen, and the screen is the whole complaint — "it displays some weird thing and I
//! cannot interact further". ratatui rewrites only CHANGED cells, so a child's last bytes survive
//! a redraw unless something clears first, and a mode the child left set (a shifted-in G1 charset,
//! a scroll region) survives everything until it is reset by name.
//!
//! WHAT THIS ATTRIBUTES, exactly, each checked by deleting it: the two clears (the frame loses the
//! dashboard's own chrome) and `ESC [ r` (the pane stays scrolling in rows 1..9). The charset and
//! cursor resets in `RESET_INHERITED_MODES` are defensive and NOT attributed — removing either
//! leaves this test passing, even with the child shifting into G1. They stay because the bug
//! report described box-drawing glyphs, but do not claim this test defends them.
//!
//! Driven through `$EDITOR`, which is the cheapest of the dozen handoffs: no engine, no network and
//! no re-exec afterwards, so what is observed is the repaint and nothing else.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use agent_manager::tmux::{Driver, TmuxDriver};

use crate::keystrokes::{send_key, send_keys_atomic};
use crate::probe::{TmuxSocket, tmux_available, wait_for_pane_text_within};
use crate::seed::seed_standard_loop_session;

/// A string no dashboard frame can contain, so finding it means the child's output survived.
const SCRIBBLE: &str = "ZZ-CHILD-SCRIBBLE-ZZ";

/// An `$EDITOR` that behaves like the worst real one: it writes over the screen, leaves the
/// terminal in modes it never restores, and exits 0 having saved a buffer.
///
/// The escapes are the ones `RESET_INHERITED_MODES` answers: `ESC ) 0` puts the line-drawing set in
/// G1 AND `SO` shifts into it — a child that only loads G1 without shifting leaves nothing to see,
/// which is why the shift is here — plus `ESC [ 2 ; 10 r` for a scroll region and `ESC [ ? 25 l`
/// for a hidden cursor. A child that exits mid-screen leaves exactly this.
///
/// ONE of the three is attributable: delete `ESC [ r` and the pane is still scrolling in rows 1..9
/// when this test looks. The other two are not, measured by deleting each: the cursor because
/// ratatui hides it on every draw (so `hidden` is the baseline and there is nothing to restore),
/// and the charset because the dashboard's own letters come back readable even with G1 shifted in
/// and `ESC ) B` removed. The shift is still sent, so a future change that makes the charset
/// matter will have a child that provokes it.
fn scribbling_editor(root: &Path) -> std::path::PathBuf {
    let script = root.join("editor.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             printf '\\033[2J\\033[H'\n\
             printf '{SCRIBBLE} {SCRIBBLE} {SCRIBBLE}\\n'\n\
             printf '\\033)0\\033[2;10r\\033[?25l\\016'\n\
             printf 'typed in the editor\\n' > \"$1\"\n\
             exit 0\n"
        ),
    )
    .expect("write the stub editor");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("make the stub executable");
    script
}

#[test]
#[ignore = "acceptance: real terminal handoff over tmux"]
fn a_frame_after_a_foreground_child_carries_none_of_its_output() {
    if !tmux_available() {
        eprintln!("skipping terminal-handoff acceptance: tmux not available");
        return;
    }

    // DECLARED BEFORE THE SOCKETS, so reverse-drop kills the servers (and with them pmtui) BEFORE
    // the root is deleted. The other order deletes the tree under a live dashboard, whose next
    // atomic write does `create_dir_all` and leaves a directory the `TempDir` has forgotten.
    let dir = tempfile::tempdir().expect("scratch root");
    let host = TmuxSocket::new("am-handoff");
    let inner = TmuxSocket::new("am-handoff-inner");
    let registry = dir.path().join("registry.json");
    seed_standard_loop_session(&registry, dir.path(), "alpha");
    let editor = scribbling_editor(dir.path());

    let command = format!(
        "env EDITOR='{}' VISUAL='{}' '{}' --registry '{}' --socket '{}'",
        editor.display(),
        editor.display(),
        env!("CARGO_BIN_EXE_pmtui"),
        registry.display(),
        inner.name()
    );
    let status = Command::new("tmux")
        .args([
            "-L",
            host.name(),
            "new-session",
            "-d",
            "-s",
            "ui",
            "-x",
            "120",
            "-y",
            "32",
            &command,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("launch scratch pmtui");
    assert!(status.success());
    let driver = TmuxDriver::with_socket(host.name());
    assert!(wait_for_pane_text_within(
        &driver,
        "ui",
        "SESSIONS",
        Duration::from_secs(5)
    ));

    // THE BASELINE, taken before any child runs. Whether a TUI shows its cursor is the TUI's own
    // business, so "the child's mode outlived it" can only mean "different from this".
    let before = pane_modes(host.name());

    // `s` opens the inline composer on the seeded row; `^X^E` is the ONE chord that hands the
    // terminal to `$EDITOR`.
    assert!(send_key(host.name(), "ui", "s"));
    assert!(
        wait_for_pane_text_within(&driver, "ui", "Message", Duration::from_secs(5)),
        "the composer never opened: {}",
        driver.capture_tail("ui", 40).unwrap_or_default()
    );
    assert!(send_keys_atomic(host.name(), "ui", &["C-x", "C-e"]));

    // THE CHILD RAN: its text reached the saved buffer, which is the only proof that does not
    // depend on the screen it scribbled on.
    assert!(
        wait_for_pane_text_within(
            &driver,
            "ui",
            "typed in the editor",
            Duration::from_secs(15)
        ),
        "the editor's buffer never came back into the composer: {}",
        driver.capture_tail("ui", 40).unwrap_or_default()
    );

    // AND THE FRAME IS THE DASHBOARD'S OWN. `capture_tail` strips escapes, so these are the
    // CHARACTERS tmux stored in the grid: this catches the clears, and would catch a charset the
    // dashboard's own letters came back translated by.
    let frame = driver.capture_tail("ui", 40).expect("capture the frame");
    assert!(
        !frame.contains(SCRIBBLE),
        "the child's output survived the repaint: {frame}"
    );
    assert!(
        frame.contains("SESSIONS") && frame.contains("alpha"),
        "the dashboard did not repaint its own chrome in its own charset: {frame}"
    );

    // The pane is not left scrolling inside the child's region. Asked of TMUX rather than of the
    // capture, because a scroll region leaves no glyph behind. The cursor half of this comparison
    // is a baseline check only: ratatui hides the cursor on every draw, so `hidden` is where the
    // dashboard sits anyway and the child's `ESC [ ? 25 l` changes nothing to restore.
    assert_eq!(
        pane_modes(host.name()),
        before,
        "a mode the child set outlived it"
    );
}

/// The pane modes a child can leave set and a capture cannot show.
fn pane_modes(socket: &str) -> String {
    let out = Command::new("tmux")
        .args([
            "-L",
            socket,
            "display-message",
            "-p",
            "-t",
            "=ui:",
            "#{scroll_region_upper} #{scroll_region_lower} #{?cursor_flag,shown,hidden}",
        ])
        .output()
        .expect("ask tmux for the pane's modes");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
