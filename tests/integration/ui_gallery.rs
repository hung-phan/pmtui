//! Developer-facing gallery of real pmtui frames at laptop terminal sizes.
//! The fixture uses typed scratch state and private tmux sockets, then persists
//! plain and ANSI captures under `PMTUI_UI_OUT` for visual review. It also runs in
//! the mandatory ignored real-tmux suite, so each capture first waits for text only
//! its target state draws: a passing run never names a frame after a state it missed.

use std::path::{Path, PathBuf};
use std::time::Duration;

use agent_manager::clock::{Clock, SystemClock};
use agent_manager::job::{self, AgentLoopState, JobRun};
use agent_manager::pmstate::{OpenStop, StopKind, StopStatus};
use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::state::{self, Config, ProjectPaths, Tier};
use agent_manager::tmux::{Driver, session_name};

use crate::keystrokes::{send_key, send_literal, send_mouse_click};
use crate::pmtui_fixture::{EnterFixture, PmdSibling, enter_fixture_at};
use crate::probe::wait_until;

const DEFAULT_SIZES: &str = "80x24,100x28,120x32";

#[test]
#[ignore = "developer gallery: writes real pmtui captures for visual review"]
fn laptop_ui_gallery_renders_real_main_interaction_states() {
    let output = gallery_output_dir();
    std::fs::create_dir_all(&output).expect("create pmtui gallery output");

    for (index, (width, height)) in gallery_sizes().into_iter().enumerate() {
        let fx = enter_fixture_at(
            &format!("gallery-{index}"),
            PmdSibling::Missing,
            width,
            height,
        );
        assert!(fx.up, "pmtui did not paint at {width}x{height}");
        // PANES FIRST, THEN THE REGISTRY. Liveness is recomputed only on an IDLE tick (`after_input`
        // suppresses it after a key, because it shells `tmux has-session` per project), and every
        // gate below is satisfied by the frame already on screen — so the dashboard is never quiet
        // for 500ms again after the first load. Seeding first baked `session_live: false` into the
        // view for the whole run: all five launched rows drew `offline` in every frame of the
        // matrix. Measured both ways; see `docs/decisions.md`.
        launch_gallery_panes(&fx);
        seed_gallery(&fx);
        let g = Gallery {
            fx: &fx,
            output: &output,
            width,
            height,
        };
        // Every wait below polls for text that ONLY its target state draws, so a frame is never
        // written from the state before it. Text the previous screen already shows (a keybar
        // chip, a dormant shelf, a Board behind an overlay) cannot prove a state rendered.
        g.await_text("main", "Release Gate");
        // Then wait for the panes launched above to be SEEN.
        //
        // IT READS THE STATE WORD, NOT THE GLYPH. `\u{25cb}` is ALSO what an OFFLINE row draws, so
        // the old form (`\u{25cb} <id>`) was already true on a frame where every launched pane was
        // dead — it returned on its first poll and proved nothing, which is how the seeding order
        // above went unnoticed for the gallery's whole life. A gate that cannot fail is worse than
        // no gate.
        //
        // `[A]` IS THE DISCRIMINATION, and it costs coverage: the three never-launched `pending-*`
        // rows legitimately read `offline [S]`, so a bare `offline` test could never pass. That
        // leaves `hands-on` — launched, but `Tier::Standard` — UNCOVERED: a dead `hands-on` pane
        // renders `offline [S]` and this stays green. The later `PENDING 4` gate does not cover it
        // either, because a MISSING pane yields `agent_working == Some(false)` at once and lands it
        // in PENDING exactly as a settled one does. Covering it needs a two-line read (the row line
        // carrying the id, then the state line under it).
        //
        // ONLY ROWS THE VIEWPORT DRAWS CAN BE READ, so this is weaker still at 80x24, where the
        // list shows THREE of twelve rows and `monitoring` and `autopilot-docs` — both launched,
        // both `[A]` — are below the fold. (Four, until the stacked tier began reserving the
        // preview eleven rows instead of seven; this gate got weaker with it, measured.) What it proves at every width is that no DRAWN driven
        // row is dead, which is enough to catch the seeding bug and not enough to call the fleet
        // settled. Hence the name.
        g.await_pane("no drawn driven row is dead", |pane| {
            !pane.contains("offline [A]")
        });
        g.frame("main");

        // `2` selects the Task view; Tab no longer toggles it.
        g.key("2");
        // The Task lane title. The Session rail spells its group `NEEDS YOU (2)`, and its
        // `PAUSED / OFFLINE` group shows at larger sizes, so neither word alone proves Tasks.
        g.await_text("tasks", "NEEDS YOU 2");
        g.frame("tasks");

        let pane = fx
            .host
            .capture_tail(&fx.host_session, usize::from(height) + 4)
            .expect("capture Task card controls");
        let lines: Vec<_> = pane.lines().collect();
        let visible_start = lines.len().saturating_sub(usize::from(height));
        // The `Restart` chip exists only on the SELECTED card, so this finds the selection's own
        // chip whichever session that is.
        let (restart_x, restart_y) = lines
            .iter()
            .enumerate()
            .skip(visible_start)
            .find_map(|(row, line)| {
                let byte = line.find(" r  Restart")?;
                Some((
                    line[..byte].chars().count() as u16,
                    (row - visible_start) as u16,
                ))
            })
            .unwrap_or_else(|| panic!("Restart card action missing at {width}x{height}: {pane}"));
        assert!(send_mouse_click(
            &fx.host_socket,
            &fx.host_session,
            restart_x,
            restart_y,
        ));
        g.await_text("the selected-card Restart confirmation", "Confirm restart");
        g.key("Escape");
        g.await_gone("Task lanes after cancelling Restart", "Confirm restart");

        g.key("Enter");
        // The detail's transcript rule; Task lanes never draw it.
        g.await_text("task-inspector", "preview");
        g.frame("task-inspector");

        g.literal("s");
        // THE OVERLAY'S OWN TITLE, and NOT a session name. The keybar already offers `s Answer`,
        // so the separator distinguishes them — and the frame corner proves it is the overlay
        // rather than the detail behind it. It used to name `Release Gate`, which made this wait
        // depend on which card the selection landed on: the `Restart` chip is drawn only on the
        // SELECTED card, so the chain above runs on whatever the list draws first, and grouping by
        // machine with a last-active order moved another needy session above it.
        g.await_text("task-answer", "\u{256d} Answer \u{b7} ");
        g.frame("task-answer");
        g.key("Escape");
        g.await_gone(
            "Task detail after cancelling Answer",
            "Answer \u{b7} Release Gate",
        );

        g.literal("n");
        g.await_text("task-create", "New task");
        g.frame("task-create");
        g.key("Escape");
        g.await_gone("Task detail after cancelling create", "New task");
        g.key("Escape");
        g.await_gone("Task lanes after closing detail", "preview");

        // `l` WALKS TO PENDING, however many lanes sit between it and NEEDS YOU. The lanes read
        // most-wanted first now (NEEDS YOU, WORKING, AUTOPILOT, PENDING, PAUSED), so PENDING is the
        // fourth rather than the second — and horizontal navigation SKIPS EMPTY lanes, so the number
        // of presses is not a constant. A single `l` landed in WORKING and the settle wait below
        // then timed out on a pane that was in fact correct.
        //
        // THE STOP CONDITION IS A SELECTED PENDING CARD, the same read the gate below makes. The
        // first version stopped when the WORD "PENDING" was anywhere on screen, which a 120-column
        // board draws while the selection is still in AUTOPILOT — so the walk ended early and the
        // gate burned its whole budget, exactly the failure this loop exists to prevent.
        //
        // AND IT SETTLES AFTER EVERY PRESS. Re-checking immediately sent `l` twice for one lane,
        // because the capture lags the keypress — CI landed on `paused-release`, one lane PAST
        // PENDING, and the gate below then reported a pane that was merely overshot.
        let in_pending = || {
            g.fx.host
                .capture_tail(&g.fx.host_session, 200)
                .is_ok_and(|pane| {
                    PENDING_MEMBERS
                        .iter()
                        .any(|id| pane.lines().any(|line| selected_card(line, id)))
                })
        };
        for _ in 0..6 {
            if in_pending() {
                break;
            }
            g.literal("l");
            let _ = wait_until(Duration::from_millis(1500), in_pending);
        }
        // THE LANE'S OWN COUNT IS THE SETTLE SIGNAL, and it can only be read from inside the lane:
        // `board_column` holds a confirmed-working session in WORKING, so the Pending lane gains
        // `hands-on` only once its freshly launched pane is confirmed idle — and until then `l`
        // selects whichever card is Pending's first member so far (measured: `pending-design`).
        // The rail's glyphs cannot prove the settle (see "the settled fleet") and at 80x24 the
        // window draws two lanes, so PENDING's header is off screen until the selection is in it.
        g.await_text("the settled Pending lane", "PENDING 4");
        // One `k` re-reads the settled member list and clamps to its first card: `l` may have
        // landed on row 1 while `hands-on` was still in WORKING. A no-op when it did not.
        g.literal("k");
        // The selected card's title carries the `▸` gutter. Matched as `▸ <glyph> <id>`, because
        // side-by-side lanes put one lane's `▸` on the same screen row as the other's unselected
        // title. ANY MEMBER OF THE LANE, not `hands-on` by name: the lane draws its cards in
        // `app.projects` order, and grouping by machine with a last-active order changes which one
        // `k` clamps to. What this frame is about is a selected card inside PENDING.
        g.await_pane("tasks-pending", |pane| {
            PENDING_MEMBERS
                .iter()
                .any(|id| pane.lines().any(|line| selected_card(line, id)))
        });
        g.frame("tasks-pending");
        g.key("1");
        g.await_text("the Session view", "SESSIONS");

        g.select_session("needs-review", "Release Gate");
        g.literal("s");
        // The overlay title: the Session keybar already offers `s Answer`.
        g.await_text("answer", "Answer \u{b7} Release Gate");
        g.frame("answer");
        g.key("Escape");
        g.await_gone(
            "the Session view after cancelling Answer",
            "Answer \u{b7} Release Gate",
        );

        g.literal("/");
        g.await_text("the switcher", "Switch session");
        g.literal("monitor");
        // The echoed query plus its narrowed count: typing streams in, and `mon` already
        // narrows to one match before the rest of the query arrives.
        g.await_pane("switcher", |pane| {
            pane.contains("> monitor_") && pane.contains("1 match")
        });
        g.frame("switcher");
        g.key("Escape");
        g.await_gone(
            "the Session view after cancelling the switcher",
            "Switch session",
        );

        g.literal("?");
        // A help section heading; the keybar's `? Help` chip is not the overlay.
        g.await_text("help", "NAVIGATION");
        g.frame("help");
        g.key("Escape");
        g.await_gone("the Session view after closing help", "NAVIGATION");

        g.select_session("hands-on", "hands-on");
        g.literal("s");
        // The ACTIVE composer's keybar: the dormant shelf already shows `Message · hands-on`.
        // The composer's OWN KEY, not a label: `KEYBAR_LABELS_W` is 100, so at 80 columns every bar
        // in this product is key-only and `Esc Keep draft` has no words to match. `^X^E` is bound in
        // no other scope that is open here, and it outranks `^X^D`, so it is the last chip to shed.
        g.await_text("the Message composer", "^X^E");
        let long_message = format!(
            "{}End of the long message.",
            "Review the laptop layout while this deliberately long message wraps across several rows without truncating or drawing more than one caret. ".repeat(5)
        );
        g.literal(&long_message);
        // The typed text streams in, and every repetition ends the same way, so only the unique
        // final sentence proves the whole message was consumed. The caret is a REVERSED cell now,
        // not a drawn `_`, and `capture-pane -p` reports no attributes — so the text is the evidence
        // and the frame below is where a human checks the caret.
        g.await_pane("message-long", |pane| {
            composer_text(pane)
                .is_some_and(|text| text.ends_with(&unspaced("End of the long message.")))
        });
        assert!(
            fx.host.is_alive(&fx.host_session).unwrap_or(false),
            "long Message input crashed pmtui at {width}x{height}"
        );
        g.frame("message-long");
        // Keep the draft and return to the dashboard, the state `stop_dashboard` quits from.
        g.key("Escape");
        g.await_gone("the Session view after keeping the draft", "^X^E");

        // THE GOAL BUFFER (`g`), on a session pmd drives — the same editor as the Message field, which
        // is the whole claim of this change and the one a unit test cannot make: the chord has to reach
        // the library through a real terminal's encoding of it. `Ctrl+J` arrives as `Char('j')+CONTROL`,
        // which is why it is the newline this asserts rather than `Shift+Enter`.
        g.select_session("monitoring", "monitoring");
        g.literal("g");
        g.await_text("the Goal field", "Goal \u{b7} monitoring");
        g.literal(" then cite the source");
        g.key("C-j");
        g.literal("and keep the suite green");
        g.await_pane("goal-multiline", |pane| {
            pane.contains("then cite the source") && pane.contains("and keep the suite green")
        });
        g.frame("goal-multiline");
        g.key("Escape");
        g.await_gone(
            "the Session view after cancelling the goal",
            "Goal \u{b7} monitoring",
        );

        // THE DIRECTIVE BUFFER (`i`) and its rescind CHORD. `^X` alone is the editor prefix, so this
        // also proves it does not act on its own: the field is still open after it.
        g.literal("i");
        g.await_text("the Directive field", "Directive \u{b7} monitoring");
        g.literal("never rewrite history");
        g.key("C-x");
        g.await_text(
            "the Directive field after a bare ^X",
            "never rewrite history",
        );
        g.frame("directive");
        g.key("C-x");
        g.key("C-r");
        g.await_gone(
            "the Session view after rescinding",
            "Directive \u{b7} monitoring",
        );
    }

    println!("pmtui UI gallery: {}", output.display());
}

/// The README demo's keyframes, for `scripts/record-demo.sh`; a no-op unless `PMTUI_DEMO_OUT` is
/// set. Writes `NN-<state>.ansi` plus `frames.txt` (`<file> <seconds to hold>`).
#[test]
#[ignore = "README demo: writes keyframes only when PMTUI_DEMO_OUT is set"]
fn readme_demo_keyframes() {
    let Some(output) = std::env::var_os("PMTUI_DEMO_OUT").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&output).expect("create demo output");
    let (width, height) = (120, 32);
    let fx = enter_fixture_at("demo", PmdSibling::Missing, width, height);
    assert!(fx.up, "pmtui did not paint");
    // Holding pmd's singleton flock makes the chip read `pmd up` without a pmd that could drive
    // the inert panes.
    let _pmd = agent_manager::lease::try_acquire(&agent_manager::lease::daemon_lock_path(
        &fx.reg_path,
        &fx.agent_socket,
    ))
    .expect("probe pmd lock")
    .expect("take pmd lock");
    for (id, before, after) in DEMO_PANES {
        launch_pane(
            &fx,
            id,
            &format!("printf '{before}'; read _; printf '{after}'; exec sleep 600"),
        );
    }
    seed_gallery(&fx);
    let g = Gallery {
        fx: &fx,
        output: &output,
        width,
        height,
    };
    let mut manifest = String::new();
    let mut shot = |state: &str, hold: f32| {
        let stem = format!("{:02}-{state}", manifest.lines().count());
        write_frame(&fx, &output, width, height, &stem);
        manifest.push_str(&format!("{width}x{height}-{stem}.ansi {hold}\n"));
    };
    let preview = |name: &str| format!("\u{250c} {name} \u{b7} ");

    g.await_text("main", "Release Gate");
    g.await_pane("live panes", |pane| {
        pane.contains("pmd up") && !pane.contains("offline [A]")
    });
    g.await_text("needs-security preview", "owner decision");
    shot("sessions", 3.0);
    g.literal("j");
    g.await_text("Release Gate preview", &preview("Release Gate"));
    g.await_text("Release Gate transcript", "v0.4.1");
    shot("select-release", 1.5);
    g.literal("j");
    g.await_text("active-build preview", &preview("active-build"));
    g.await_text("active-build transcript", "cargo test");
    shot("select-build", 2.5);
    g.literal("k");
    g.await_text("Release Gate preview again", &preview("Release Gate"));
    shot("back-to-release", 1.2);
    g.literal("s");
    g.await_text("answer", "Answer \u{b7} Release Gate");
    shot("answer", 3.0);
    g.key("Down");
    g.await_text("second option", "\u{25b8} 2 Hold");
    shot("answer-pick", 1.8);
    g.key("Enter");
    g.await_gone("answer sent", "Answer \u{b7} Release Gate");
    g.await_text("answer acknowledged", "answered stop-release");
    shot("answered", 1.2);
    // Stand in for pmd: it delivers the answer to the pane and the session runs again.
    let release_pane = session_name("needs-review", &fx.proj);
    assert!(send_key(&fx.agent_socket, &release_pane, "Enter"));
    let now = SystemClock.now();
    let mut resumed = AgentLoopState::fresh(Engine::Claude, Some(300), now - 900);
    resumed.run = JobRun::Running {
        seq: 9,
        session: release_pane,
        deadline: now + 900,
    };
    resumed.last_status = Some("Holding v0.4.1 for the morning review; drafting the notes.".into());
    resumed.updated_at = now;
    save_session(&fx.proj, "needs-review", Tier::Autopilot, resumed);
    g.await_text("resumed transcript", "Drafting the release notes");
    g.await_text("resumed status", "Holding v0.4.1");
    shot("resumed", 3.5);
    g.key("2");
    g.await_text("tasks", "NEEDS YOU");
    g.await_text("tasks lanes", "WORKING");
    shot("tasks", 4.0);
    g.key("1");
    g.await_text("sessions again", "SESSIONS");
    g.literal("?");
    g.await_text("help", "NAVIGATION");
    // Scroll past the status-log path, which names a scratch directory.
    for _ in 0..3 {
        g.literal("j");
    }
    g.await_gone("help scrolled", "STATUS LOG");
    g.await_text("help still open", "NAVIGATION");
    shot("help", 4.5);
    g.key("Escape");
    g.await_gone("help closed", "NAVIGATION");
    shot("end", 2.0);
    std::fs::write(output.join("frames.txt"), manifest).expect("write demo manifest");
}

/// Inert shell panes with agent-like transcripts, so each preview shows work rather than an empty
/// terminal. `printf` text: no `'` or `%`.
const DEMO_PANES: [(&str, &str, &str); 6] = [
    (
        "needs-security",
        "> audit the dependency tree\\n\\n* Ran cargo audit\\n  1 advisory: RUSTSEC-2026-0042 in yaml-lite 0.3\\n* No patched release exists yet.\\n  The advisory needs an owner decision.\\n",
        "",
    ),
    (
        "needs-review",
        "> prepare the v0.4.1 release\\n\\n* Ran the release checklist: 14 of 14 checks pass\\n* Built v0.4.1 for linux and macos\\n* Release candidate v0.4.1 is green.\\n  Shipping now or in the morning needs a human.\\n",
        "* Answer: Hold for morning review\\n* Holding v0.4.1 until the morning review.\\n* Drafting the release notes...\\n",
    ),
    (
        "active-build",
        "> run the verification matrix\\n\\n* cargo build --locked        ok\\n* cargo clippy -D warnings    ok\\n* cargo test                  412 passed\\n* Running the tmux integration suite...\\n",
        "",
    ),
    (
        "working-tests",
        "> fix the tmux input regression\\n\\n* Reproduced it: a pasted Enter arrives twice\\n* Editing src/tmux/send.rs\\n",
        "",
    ),
    (
        "monitoring",
        "> watch the merged release checks\\n\\n* All 9 checks passed. Next check in 4m.\\n",
        "",
    ),
    (
        "autopilot-docs",
        "> refresh the guide\\n\\n* The guide is current.\\n",
        "",
    ),
];

/// One gallery size's driver: keystrokes into the hosted `pmtui`, waits that fail with the pane
/// they last saw, and frame capture.
struct Gallery<'a> {
    fx: &'a EnterFixture,
    output: &'a Path,
    width: u16,
    height: u16,
}

impl Gallery<'_> {
    fn key(&self, key: &str) {
        assert!(
            send_key(&self.fx.host_socket, &self.fx.host_session, key),
            "send {key} at {}x{}",
            self.width,
            self.height
        );
    }

    fn literal(&self, text: &str) {
        assert!(
            send_literal(&self.fx.host_socket, &self.fx.host_session, text),
            "type {text:?} at {}x{}",
            self.width,
            self.height
        );
    }

    /// Poll (bounded) until the pane satisfies `ready`. A failed capture never counts, so a
    /// dead dashboard cannot satisfy an absence check.
    fn await_pane(&self, state: &str, ready: impl Fn(&str) -> bool) {
        let rendered = wait_until(Duration::from_secs(5), || {
            self.fx
                .host
                .capture_tail(&self.fx.host_session, 200)
                .is_ok_and(|pane| ready(&pane))
        });
        assert!(
            rendered,
            "{state} never rendered at {}x{}; pane was:\n{}",
            self.width,
            self.height,
            self.fx
                .host
                .capture_tail(&self.fx.host_session, 200)
                .unwrap_or_default()
        );
    }

    fn await_text(&self, state: &str, needle: &str) {
        self.await_pane(state, |pane| pane.contains(needle));
    }

    fn await_gone(&self, state: &str, needle: &str) {
        self.await_pane(state, |pane| !pane.contains(needle));
    }

    /// Select `id` through the quick switcher and wait for the switch to land. The status line names
    /// the row by `shown`, the name the screen draws for it, which is its label when it has one.
    fn select_session(&self, id: &str, shown: &str) {
        self.literal("/");
        self.await_text("the switcher", "Switch session");
        self.literal(id);
        self.key("Enter");
        self.await_gone("the Session view after switching", "Switch session");
        self.await_text("the switched selection", &format!("selected {shown}"));
    }

    fn frame(&self, state: &str) {
        write_frame(self.fx, self.output, self.width, self.height, state);
    }
}

/// Whether `line` draws `id`'s Task card title with the selection gutter: `▸ <glyph> <id>`.
/// The sessions the gallery's fixture puts in the PENDING lane: undriven and not waiting on a
/// human. Any of them being the selected card proves the lane has the selection.
/// The ids that are ONLY ever in the PENDING lane — the four `Tier::Standard` rows, which
/// `board_column` sends there whenever they are enabled and not confirmed working.
///
/// `monitoring` WAS IN THIS LIST AND IS NOT A MEMBER: it is seeded `Tier::Autopilot`, so it lands
/// in AUTOPILOT. Both the walk into the lane and the gate on a selected card read this list, so a
/// non-member let each of them accept a selection in the WRONG LANE — CI stopped the walk on a
/// selected `monitoring` card in AUTOPILOT at 80x24 and then timed out waiting for `PENDING 4`,
/// which the window had never reached.
const PENDING_MEMBERS: [&str; 4] = [
    "hands-on",
    "pending-design",
    "pending-docs",
    "pending-refactor",
];

fn selected_card(line: &str, id: &str) -> bool {
    line.match_indices("\u{25b8} ").any(|(at, marker)| {
        let mut after = line[at + marker.len()..].chars();
        after.next();
        after.as_str().starts_with(&format!(" {id}"))
    })
}

/// The Message composer's text as drawn, WITH EVERY SPACE DROPPED. `None` when no composer is on
/// screen.
///
/// The composer is the rightmost pane in both layouts, so each of its rows ends with its right
/// border and its text starts after the last border before that. Spaces go because WHERE THE ROWS
/// BREAK IS THE LIBRARY'S BUSINESS: `ratatui-textarea` wraps on word boundaries and counts
/// punctuation as one of them, so at 120 columns it put `message` on one row and `.` on the next.
/// Neither concatenating the rows nor joining them on a space reconstructs that, and pinning the
/// breaks would make this test assert the library's line-breaking rather than ours. Comparing the
/// character sequence modulo wrapping whitespace still proves the whole message arrived and nothing
/// was truncated, which is what the long-message case is for.
fn composer_text(pane: &str) -> Option<String> {
    let mut rows = pane
        .lines()
        .skip_while(|row| !row.contains("\u{250c} Message \u{b7} "));
    rows.next()?;
    let mut text = String::new();
    for row in rows {
        let Some(body) = row.trim_end().strip_suffix('\u{2502}') else {
            break;
        };
        let Some((_, inner)) = body.rsplit_once('\u{2502}') else {
            break;
        };
        text.extend(inner.chars().filter(|c| !c.is_whitespace()));
    }
    Some(text)
}

/// `text` with its whitespace dropped — the form [`composer_text`] returns.
fn unspaced(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn gallery_output_dir() -> PathBuf {
    std::env::var_os("PMTUI_UI_OUT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("target/pmtui-ui"),
        PathBuf::from,
    )
}

fn gallery_sizes() -> Vec<(u16, u16)> {
    std::env::var("PMTUI_UI_SIZES")
        .unwrap_or_else(|_| DEFAULT_SIZES.to_string())
        .split(',')
        .map(|size| {
            let (width, height) = size
                .trim()
                .split_once('x')
                .unwrap_or_else(|| panic!("invalid PMTUI_UI_SIZES entry {size:?}"));
            let width = width
                .parse::<u16>()
                .unwrap_or_else(|_| panic!("invalid gallery width in {size:?}"));
            let height = height
                .parse::<u16>()
                .unwrap_or_else(|_| panic!("invalid gallery height in {size:?}"));
            (width, height)
        })
        .collect()
}

fn seed_gallery(fx: &EnterFixture) {
    let now = SystemClock.now();
    let mut entries = vec![
        entry(
            &fx.proj,
            "needs-review",
            "Choose the release window",
            true,
            Engine::Claude,
            Some(300),
        ),
        entry(
            &fx.proj,
            "needs-security",
            "Approve the dependency exception",
            true,
            Engine::Claude,
            Some(300),
        ),
        entry(
            &fx.proj,
            "active-build",
            "Run the repository verification matrix",
            true,
            Engine::Codex,
            Some(120),
        ),
        entry(
            &fx.proj,
            "working-tests",
            "Fix the remaining tmux regression",
            true,
            Engine::Codex,
            Some(120),
        ),
        entry(
            &fx.proj,
            "monitoring",
            "Watch the merged release checks",
            true,
            Engine::Claude,
            Some(300),
        ),
        entry(
            &fx.proj,
            "autopilot-docs",
            "Refresh product documentation",
            true,
            Engine::Claude,
            Some(300),
        ),
        entry(
            &fx.proj,
            "hands-on",
            "Prototype the keyboard workflow",
            true,
            Engine::Claude,
            None,
        ),
        entry(
            &fx.proj,
            "pending-design",
            "Review the task inspector layout",
            true,
            Engine::Claude,
            None,
        ),
        entry(
            &fx.proj,
            "pending-refactor",
            "Simplify the board projection",
            true,
            Engine::Codex,
            None,
        ),
        entry(
            &fx.proj,
            "pending-docs",
            "Write the local development guide",
            true,
            Engine::Claude,
            None,
        ),
        entry(
            &fx.proj,
            "paused-cleanup",
            "Remove stale fixture state",
            false,
            Engine::Codex,
            None,
        ),
        entry(
            &fx.proj,
            "paused-release",
            "Prepare the next release branch",
            false,
            Engine::Claude,
            None,
        ),
    ];
    entries[0].display_name = Some("Release Gate".into());
    entries[5].forked_from = Some("active-build".into());
    // A COORDINATOR AND ITS FLEET, two levels deep, because that is now a first-class shape and
    // the gallery is what the published screenshots are taken from: a page with no lineage would
    // document a list the product no longer draws.
    //
    // EVERY ROW IN THE CHAIN MUST LAND IN THE SAME GROUP AS ITS PARENT, or the page shows the
    // opposite of the feature — `row_depth` counts only in-group ancestors, so a child whose parent
    // is elsewhere is drawn flush (which is the safety property, demonstrated by the needy rows).
    // These three are all AUTOPILOT with a launched pane.
    //
    // THE DEEPER ROW TAKES THE SHORTER NAME, because the indent is paid out of the name field: two
    // columns per level, so `working-tests` (12) is whole at depth 1 and `monitoring` (10) is whole
    // at depth 2. It is also what keeps the readiness gate above able to see the ids in full.
    //
    // NOT `autopilot-docs`, which is the FORK fixture: a fork copies `spawned_by` from its source,
    // so a fork of a parentless row cannot have one. The gallery only shows shapes the product can
    // actually produce.
    entries[3].spawned_by = Some("active-build".into());
    entries[4].spawned_by = Some("working-tests".into());
    Registry { projects: entries }
        .save(&fx.reg_path)
        .expect("write gallery registry");

    let mut needs = AgentLoopState::fresh(Engine::Claude, Some(300), now - 900);
    needs.run = JobRun::Blocked {
        stop_ids: vec!["stop-release".into()],
        since: now - 420,
    };
    needs.last_status = Some(
        "Release candidate is green; deployment ownership still needs a human decision.".into(),
    );
    needs.last_plan = Some("Wait for the release-window decision, then continue.".into());
    needs.open_stops = vec![OpenStop {
        id: "stop-release".into(),
        kind: StopKind::Ambiguity,
        pane_dialog: None,
        channel: None,
        context_ref: Some("release checklist".into()),
        question: Some("Ship in the current window or hold for the morning review?".into()),
        options: vec!["Ship now".into(), "Hold for morning review".into()],
        authorized_responders: Vec::new(),
        message_id: None,
        first_posted: now - 420,
        last_polled: None,
        last_seen_reply_ts: None,
        status: StopStatus::AwaitingReply,
    }];
    save_session(&fx.proj, "needs-review", Tier::Autopilot, needs);
    let mut needs_security = AgentLoopState::fresh(Engine::Claude, Some(300), now - 800);
    needs_security.run = JobRun::Blocked {
        stop_ids: vec!["stop-security".into()],
        since: now - 180,
    };
    needs_security.last_status = Some("Dependency exception needs an owner decision.".into());
    needs_security.open_stops = vec![OpenStop {
        id: "stop-security".into(),
        kind: StopKind::Ambiguity,
        pane_dialog: None,
        channel: None,
        context_ref: Some("security review".into()),
        question: Some("Accept the bounded exception or replace the dependency?".into()),
        options: vec!["Accept exception".into(), "Replace dependency".into()],
        authorized_responders: Vec::new(),
        message_id: None,
        first_posted: now - 180,
        last_polled: None,
        last_seen_reply_ts: None,
        status: StopStatus::AwaitingReply,
    }];
    save_session(&fx.proj, "needs-security", Tier::Autopilot, needs_security);

    let mut active = AgentLoopState::fresh(Engine::Codex, Some(120), now - 1800);
    active.run = JobRun::Running {
        seq: 8,
        session: session_name("active-build", &fx.proj),
        deadline: now + 900,
    };
    active.last_status = Some(
        "Running the repository verification matrix and checking the responsive dashboard.".into(),
    );
    active.last_plan = Some("Finish verification, inspect captures, then commit.".into());
    active.updated_at = now - 8;
    save_session(&fx.proj, "active-build", Tier::Autopilot, active);
    let mut tests = AgentLoopState::fresh(Engine::Codex, Some(120), now - 1200);
    tests.run = JobRun::Running {
        seq: 5,
        session: session_name("working-tests", &fx.proj),
        deadline: now + 600,
    };
    tests.last_status = Some("Reproducing the tmux input regression.".into());
    tests.last_plan = Some("Fix, rerun, then report.".into());
    save_session(&fx.proj, "working-tests", Tier::Autopilot, tests);

    let mut monitoring = AgentLoopState::fresh(Engine::Claude, Some(300), now - 3600);
    monitoring.run = JobRun::Monitoring { until: now + 247 };
    monitoring.last_status = Some("All checks passed; monitoring the next scheduled wake.".into());
    monitoring.last_plan = Some("Recheck CI and report only if state changes.".into());
    monitoring.updated_at = now - 53;
    save_session(&fx.proj, "monitoring", Tier::Autopilot, monitoring);
    let mut docs = AgentLoopState::fresh(Engine::Claude, Some(300), now - 2400);
    docs.run = JobRun::Monitoring { until: now + 360 };
    docs.last_status = Some("Documentation is current; waiting for the next wake.".into());
    save_session(&fx.proj, "autopilot-docs", Tier::Autopilot, docs);

    let mut hands_on = AgentLoopState::fresh(Engine::Claude, None, now - 300);
    hands_on.last_status = Some("Interactive session ready for the next message.".into());
    hands_on.last_plan = Some("You drive it.".into());
    save_session(&fx.proj, "hands-on", Tier::Standard, hands_on);
    for id in ["pending-design", "pending-refactor", "pending-docs"] {
        save_session(
            &fx.proj,
            id,
            Tier::Standard,
            AgentLoopState::fresh(Engine::Claude, None, now - 120),
        );
    }

    let mut paused = AgentLoopState::fresh(Engine::Codex, None, now - 7200);
    paused.last_status = Some("Cleanup paused before any destructive action.".into());
    save_session(&fx.proj, "paused-cleanup", Tier::Standard, paused);
    save_session(
        &fx.proj,
        "paused-release",
        Tier::Standard,
        AgentLoopState::fresh(Engine::Claude, None, now - 3600),
    );
}

fn entry(
    root: &Path,
    id: &str,
    title: &str,
    enabled: bool,
    engine: Engine,
    cadence_s: Option<u64>,
) -> ProjectEntry {
    ProjectEntry {
        id: id.into(),
        display_name: None,
        root: root.to_path_buf(),
        enabled,
        mode: Mode::AgentLoop,
        engine: Some(engine),
        worker_model: None,
        initial_prompt: None,
        task_title: Some(title.into()),
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s,
    }
}

fn save_session(root: &Path, id: &str, autonomy: Tier, ledger: AgentLoopState) {
    let paths = ProjectPaths::for_session(root, id);
    state::write_json_atomic(
        &paths.config(),
        &Config {
            autonomy,
            step_timeout_s: 1800,
            max_failures: 3,
            stuck_threshold: 3,
            coordinator_lease_s: 1860,
            decider_engine: Engine::Claude,
            decider_model: None,
        },
    )
    .expect("write gallery config");
    state::write_text_atomic(&paths.brief(), "Keep the UI fixture safe and inspectable.")
        .expect("write gallery goal");
    job::save(&paths, &ledger).expect("write gallery ledger");
}

fn launch_gallery_panes(fx: &EnterFixture) {
    launch_pane(
        fx,
        "active-build",
        "printf 'Compiling the responsive workbench...\\n'; exec sleep 600",
    );
    launch_pane(
        fx,
        "working-tests",
        "printf 'Reproducing the tmux input regression...\\n'; exec sleep 600",
    );
    for id in ["monitoring", "autopilot-docs", "hands-on"] {
        launch_pane(fx, id, "printf '> \\n'; exec cat");
    }
}

fn launch_pane(fx: &EnterFixture, id: &str, command: &str) {
    fx.agent
        .launch_interactive(
            &session_name(id, &fx.proj),
            &fx.proj,
            &["/bin/sh".into(), "-c".into(), command.into()],
            &agent_manager::tmux::ManagedEnv::default(),
        )
        .unwrap_or_else(|error| panic!("launch gallery pane {id}: {error:#}"));
}

fn write_frame(fx: &EnterFixture, output: &Path, width: u16, height: u16, state: &str) {
    let lines = usize::from(height).saturating_add(4);
    let plain = fx
        .host
        .capture_tail(&fx.host_session, lines)
        .expect("capture plain pmtui frame");
    let ansi = fx
        .host
        .capture_tail_styled(&fx.host_session, lines)
        .expect("capture styled pmtui frame");
    assert!(
        plain.contains("pmtui"),
        "blank {state} frame at {width}x{height}"
    );
    let stem = format!("{width}x{height}-{state}");
    std::fs::write(output.join(format!("{stem}.txt")), plain).expect("write plain UI frame");
    std::fs::write(output.join(format!("{stem}.ansi")), ansi).expect("write ANSI UI frame");
}
