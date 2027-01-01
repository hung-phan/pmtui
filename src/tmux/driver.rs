//! The `Driver` trait the daemon spawns a step through, the handle and outcome
//! types that cross it, and [`observe`], which turns "done-signal present?" plus
//! "session alive?" into an [`Observation`]. The trait and the completion protocol
//! belong in one file because the protocol is what the trait exists for.
//!
//! Completion detection (validated by spike): the step command is wrapped so
//! that on exit it writes its exit code *atomically* (temp + rename) to a
//! done-signal file. The daemon decides from (done-signal present?, alive?):
//!   - done-signal present         -> Completed(exit_code)   [authoritative]
//!   - absent & session alive       -> Running
//!   - absent & session gone        -> Orphaned (crashed/killed before signal)
//!
//! Because a step writes the signal microseconds before its pane dies, "done
//! always wins": [`observe`] re-reads the signal after seeing the session gone,
//! closing the write-then-die race.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

use crate::clock::Epoch;

use super::launch::{LaunchError, LaunchOutcome, ManagedEnv};

/// A launched step's handle: the session name plus the files the wrapper writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepHandle {
    pub session: String,
    pub done_signal: PathBuf,
    pub log: PathBuf,
    /// WHICH SERVER PROCESS THIS LAUNCH ACTUALLY RAN ON, reported by the `new-session` that started
    /// it rather than by a query afterwards — a later query is a second observation and can answer
    /// about a different server than the one that hosted the launch. `None` when tmux did not
    /// report it, which is UNVERIFIABLE and never compares equal. See [`ServerAnswer`].
    /// → `docs/decisions.md`, "a socket path is an address, not a server process".
    pub server: Option<String>,
}

/// Outcome of observing a launched step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observation {
    Running,
    Completed {
        exit_code: i32,
    },
    Orphaned,
    /// NOTHING THIS LAUNCH'S SERVER SAID COULD BE TRUSTED YET — not "it is gone".
    ///
    /// `is_alive` ran `tmux has-session` and answered `Ok(false)` for an unreachable socket exactly
    /// as it did for a session that really ended, so `observe` called both `Orphaned`. For a decider
    /// consult that abandoned the run BEFORE its deadline, escalated a question that was still valid,
    /// and incremented `no_result_streak` — three of which latch the decider off. Reported by
    /// `pmtui-codex` on 2026-12-23.
    ///
    /// The caller must RETRY within its existing deadline: consume nothing, move no deadline, count
    /// no failure. A deadline that expires still escalates, because that check runs before `observe`
    /// and independently of it.
    /// → `docs/decisions.md`, "silence is not an orphan".
    CannotObserveYet,
}

/// WHAT A `kill-session` ACTUALLY PROVES — mutation evidence, not identity.
///
/// `terminate` is idempotent by contract, so every "there is nothing there" wording has to be a
/// success for a RESTART. But a destructive caller needs more than "not an error": it needs to know
/// whether anything was killed. `pmtui-codex` reproduced the gap against `aedc818` with no
/// replacement server — it moved a live child's private socket PATHNAME, verified the pane was still
/// alive, and `session --remove --yes` returned 0, "removed", taking the checkout and the row. The
/// connection error was normalized to a success before the caller's `Err` guard could see it.
///
/// THIS IS NOT THE IDENTITY QUESTION. `kill-session`'s stderr carries no `#{pid}`, so none of these
/// says WHICH server answered; a kill that lands on a replacement at the same address is
/// [`Killed::Confirmed`] and still wrong. A strict unconfirmed outcome fixes SILENCE and binding
/// fixes SUBSTITUTION — two fixes, on `pmtui-codex`'s explicit instruction. The second one landed as
/// [`Driver::terminate_bound`], which returns THIS type: an unbindable or mismatched kill reads
/// `Unconfirmed`, so a caller's existing guard catches it with no new vocabulary.
/// → `docs/decisions.md`, "a server that did not answer has not said no".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Killed {
    /// Exit 0: an addressed server executed the kill.
    Confirmed,
    /// A SERVER ANSWERED and named the target as absent — `can't find session: <name>`, measured on
    /// 3.6a. ONLY that wording: `no sessions` reaches `Unconfirmed` instead, because it names no
    /// target and so cannot be attributed. A namesake elsewhere is the substitution question.
    AlreadyGone,
    /// NOTHING ANSWERED — no server at that address, or the socket is unreachable. NO CONFIRMED
    /// KILL. A destructive caller must not publish a cancellation or delete anything on this.
    Unconfirmed { detail: String },
}

impl Killed {
    /// Did anything at that ADDRESS settle the question of a kill?
    ///
    /// NOT AUTHORITY TO DELETE FILES, and it must never be described as such. `pmtui-codex`
    /// reproduced the limit: against a stable replacement server with no same-named pane, the answer
    /// was `AlreadyGone` on the replacement while the original job and its viewer were still alive —
    /// and a removal acting on it took the checkout and the row. No kill succeeded and there was no
    /// probe-to-kill race. This predicate rules out SILENCE; it cannot rule out SUBSTITUTION,
    /// because `kill-session` cannot say which server answered.
    ///
    /// So a destructive caller needs BOTH this and an identity it trusts. The ordinary
    /// already-stopped case is served without a kill at all: when an incarnation-aware
    /// `observe_server` shows the launch's OWN recorded server and the target absent, a row can be
    /// retired. A mismatched identity, a missing one, or an unreachable address cannot supply that.
    ///
    /// SO READ WHERE THE VALUE CAME FROM. From [`Driver::terminate_bound`] with an expectation, both
    /// halves are already in it — the kill could not have landed anywhere else. From
    /// [`Driver::terminate`], this is still the address-level half alone.
    /// → `docs/decisions.md`, "a kill nobody answered is not a kill".
    pub fn kill_is_settled(&self) -> bool {
        !matches!(self, Killed::Unconfirmed { .. })
    }
}

/// WHICH SERVER ANSWERED, as an incarnation rather than an address.
///
/// A socket PATH names an address, and the server process behind it can change: `pmtui-codex` moved
/// a live private socket away, started a new server at its former path, and that replacement
/// correctly reported the child absent while the ORIGINAL server still held that pane with a viewer
/// attached. Both servers answer truthfully about themselves; only the identity distinguishes them.
///
/// `<pid>:<start_time>`, both reported by tmux itself in the same response as the listing, because a
/// second query is a second observation and can answer about a different server. Measured on 3.6a:
/// `#{start_time}` is the SERVER'S, not the session's — two sessions created two seconds apart on
/// one server report the same value — and `display-message -p` answers on a live but EMPTY server,
/// where `list-sessions` exits 0 with zero lines.
///
/// WHAT IT PROVES, AND WHAT IT DOES NOT. Two LIVE servers in one PID namespace cannot share a pid,
/// so a different answering pid proves the answerer is NOT the expected server. It does not prove the
/// expected server died; it is not a launch identity; and it does not prove a session of the same
/// name was never recreated on the same server. `pmtui-codex` named all three after watching me
/// slide towards the first.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerAnswer {
    /// A server answered. `identity` is absent when it could not be read at all — an older tmux
    /// renders the format empty — which is UNVERIFIABLE and must never compare equal to anything.
    Answered {
        identity: Option<String>,
        present: bool,
    },
    /// Nothing answered: no server at that address, or this process cannot reach it.
    Unasked,
}

/// The tmux operations the daemon needs. Real: [`TmuxDriver`](super::TmuxDriver); test: `FakeDriver`.
pub trait Driver: Send + Sync {
    /// Spawn `command` (argv) as a detached session named `session`, running in
    /// `cwd`, wrapped so its exit code lands in `done_signal` and its combined
    /// output in `log`.
    fn spawn_step(
        &self,
        session: &str,
        cwd: &Path,
        command: &[String],
        done_signal: &Path,
        log: &Path,
    ) -> Result<StepHandle>;

    /// Is the session still alive?
    ///
    /// TWO-VALUED, AND THAT IS ITS LIMIT: a server that answered "no such session" and a server
    /// that did not answer at all both come back `Ok(false)`. Every caller that would DELETE or
    /// FINALIZE something on the answer wants [`Driver::observe_server`] instead, which names the
    /// server that answered. A two-valued probe cannot, and an earlier three-valued one could not
    /// either: `Liveness` separated the two silences but not the two SERVERS, so it was superseded
    /// and then removed. → `docs/decisions.md`, "a socket path is an address, not a server process".
    fn is_alive(&self, session: &str) -> Result<bool>;

    /// WHO ANSWERED AND WHETHER THE TARGET IS THERE, in ONE observation.
    ///
    /// Additive on purpose: `is_alive` stays the cheap probe every ordinary caller uses, and the
    /// expectation and the comparison live in broker policy rather than here, so a driver that
    /// claims nothing needs no change. The default claims nothing — `Unasked` — because a driver
    /// that cannot name the server it reached must not be read as having attested anything.
    /// → `docs/decisions.md`, "a socket path is an address, not a server process".
    fn observe_server(&self, _session: &str) -> Result<ServerAnswer> {
        Ok(ServerAnswer::Unasked)
    }

    /// WHEN EACH SESSION ON THIS SERVER LAST DID ANYTHING, as `#{session_activity}` reports it.
    ///
    /// THE ONLY SOURCE OF A SESSION'S ACTIVITY THAT EXISTS WITHOUT pmd. A row's age used to come
    /// from the ledger's `updated_at` alone, which pmd writes — so a session pmd has never driven
    /// had no age at all and the column read `—` beside a terminal that moved seconds ago. Six rows
    /// on a real fleet. tmux has known this all along.
    ///
    /// ONE CALL PER SERVER, never one per row: `list-sessions` answers for every session at once,
    /// and a per-row probe twice a second is what this avoids. The default is EMPTY, so a fake
    /// driver needs no change and a caller must treat absence as "no answer" rather than "no
    /// activity". → `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the
    /// fallback".
    fn session_activity(&self) -> std::collections::HashMap<String, crate::clock::Epoch> {
        std::collections::HashMap::new()
    }

    /// START THIS SERVER AND KEEP IT ANSWERING AFTER ITS LAST SESSION ENDS (`exit-empty off`).
    ///
    /// For a launch whose pane is the ONLY thing on its server: by default tmux exits with its last
    /// session, so the one witness that could say "this launch is gone" dies with the launch and
    /// [`ServerAnswer::Unasked`] stands for ever. A server that outlives its sessions still names
    /// itself and still reports the session absent, which is the only verdict cleanup may act on.
    ///
    /// SERVER-WIDE, so it is only ever called on a server its caller OWNS — never on one a human
    /// attaches to. Defaulted to a no-op: a fake has no server, and a caller must opt in per server.
    /// → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done signal
    /// is not evidence".
    fn keep_server_answering(&self) -> Result<()> {
        Ok(())
    }

    /// The private tmux server socket this driver is pinned to, when it has one.
    ///
    /// RECORDED WITH A CHILD, so a later reader probes the server the child actually runs on: a
    /// tmux server outlives the dashboard that started it, and `is_alive` on the wrong socket
    /// answers `Ok(false)` rather than failing. → `agent_manager::spawn::ReceiptSession::socket`.
    /// Defaulted to `None` so a fake driver needs no socket of its own.
    fn socket(&self) -> Option<&str> {
        None
    }

    /// Capture up to the last `lines` of the pane, for diagnostics only.
    fn capture_tail(&self, session: &str, lines: usize) -> Result<String>;

    /// Capture the pane as [`Driver::capture_tail`] but WITH escape sequences intact
    /// (`capture-pane -e`), for the preview and the readers that need a cell's style:
    /// [`classify_pane_styled`](super::classify_pane_styled) and pmtui's send gate.
    ///
    /// A SEPARATE method on purpose: [`classify_pane`](super::classify_pane),
    /// [`classify_dialog`](super::classify_dialog) and the stall/idle detection match on literal
    /// pane text, so an SGR escape dropped inside an `esc to interrupt` hint stops matching and the
    /// session reads Idle mid-response. Defaults to [`Driver::capture_tail`] so a driver that has
    /// not opted in still renders, unstyled.
    fn capture_tail_styled(&self, session: &str, lines: usize) -> Result<String> {
        self.capture_tail(session, lines)
    }

    /// Kill the session if it exists (idempotent).
    /// End the session. Idempotent by contract: "there is nothing there" is NOT an error.
    ///
    /// Returns WHAT WAS PROVED, because "not an error" is not "something was killed" — see
    /// [`Killed`]. A caller that only wants the session gone can ignore the value.
    ///
    /// A caller about to delete or finalize SHOULD check [`Killed::kill_is_settled`], and not every
    /// one does: `remove`, the harvest's cancel, `fork_core`'s discard and `job_engine`'s
    /// `settled_kill` do; the decider-consult reaps only LOG an unconfirmed kill (deliberately —
    /// they leak a short-lived pane rather than destroying work), and the stray-worker and
    /// ledger-rollback kills in `job_engine` discard it. Those are recorded in
    /// `docs/review-backlog.md` rather than described here as if they were already fixed.
    ///
    /// NOR DOES IT SAY WHICH SERVER ANSWERED, which a destructive caller needs as well:
    /// [`Driver::terminate_bound`] is that, and this one stays the unbound call every ordinary
    /// caller uses.
    fn terminate(&self, session: &str) -> Result<Killed>;

    /// [`Driver::terminate`], BOUND TO THE SERVER AN OBSERVATION ALREADY NAMED — one connection, so
    /// nothing can answer the address between the test and the kill.
    ///
    /// `expected` is the `<pid>:<start_time>` the caller attested (a row's `launch.server`). `None`
    /// means the caller HAS no identity to bind to — a chat child records none by design — and keeps
    /// today's unbound behaviour, because refusing it would strand every such row.
    ///
    /// The default REFUSES an expectation instead of delegating: a driver that cannot bind a kill
    /// has not proved one, and `Unconfirmed` is what a destructive caller must see then.
    /// → `docs/decisions.md`, "a kill reaches the server the probe cleared".
    fn terminate_bound(&self, session: &str, expected: Option<&str>) -> Result<Killed> {
        match expected {
            None => self.terminate(session),
            Some(expected) => Ok(Killed::Unconfirmed {
                detail: format!(
                    "this driver cannot bind a kill of {session} to tmux server {expected}"
                ),
            }),
        }
    }

    /// Ask the session's process group to stop (SIGTERM), without killing the terminal.
    ///
    /// The POLITE half of cancelling a job, and the reason it is separate from [`Driver::terminate`]:
    /// `claude -p` exits 143 on SIGTERM after running its `SessionEnd` hooks and terminating the
    /// process tree of anything it started, so a signal first is what reaps a child's own children. A
    /// kill is still the fallback — the caller terminates on a later frame if the session is still
    /// alive — so this never has to succeed for a cancel to finish.
    ///
    /// Idempotent and best-effort: a session that is already gone is `Ok`. Defaults to
    /// [`Driver::terminate`] so a driver that has not opted in still stops the job.
    fn request_stop(&self, session: &str) -> Result<()> {
        // THE OUTCOME IS DROPPED ON PURPOSE: a stop request is best-effort by contract and the kill
        // is its fallback, so "nothing answered" here is not a decision anybody acts on.
        self.terminate(session).map(|_| ())
    }

    /// [`Driver::request_stop`], BOUND THE SAME WAY [`Driver::terminate_bound`] is. The pane pid a
    /// `TERM` is aimed at comes from a second invocation otherwise, so a replaced server hands out a
    /// STRANGER'S process group — the same defect as the kill, with a signal instead of a kill.
    /// `None` keeps today's unbound lookup. `Err` is the refusal, which the cancel path already
    /// records as a signal that did not go.
    fn request_stop_bound(&self, session: &str, expected: Option<&str>) -> Result<()> {
        match expected {
            None => self.request_stop(session),
            Some(expected) => {
                bail!("this driver cannot bind a stop of {session} to tmux server {expected}")
            }
        }
    }

    /// Type `text` into a live interactive session and submit it (a nudge into the persistent agent).
    /// Literal text then a SEPARATE Enter, with a short bracketed-paste guard delay between;
    /// multiline/large text goes via a tmux paste-buffer. A long Codex paste receives the second
    /// Enter its collapsed-paste composer requires. Best-effort: a dead session surfaces as `Err`.
    /// Default `Err`s ("this driver can't type") so a driver that hasn't opted in never silently
    /// drops a nudge; [`TmuxDriver`](super::TmuxDriver) and `FakeDriver` override it.
    fn send_keys(&self, session: &str, text: &str) -> Result<()> {
        let _ = text;
        bail!("send_keys is not supported by this Driver (session {session})");
    }

    /// Move a numbered dialog's live highlight from `current` to `target`, then
    /// submit exactly once. This is deliberately separate from [`Driver::send_keys`]:
    /// `Up`/`Down`/`Enter` are terminal key names, not text that may be pasted into a
    /// composer. The caller must hold the session's `input.lock` and revalidate the
    /// dialog immediately before calling.
    fn select_dialog_option(&self, session: &str, current: usize, target: usize) -> Result<()> {
        let _ = (current, target);
        bail!("select_dialog_option is not supported by this Driver (session {session})");
    }

    /// Actively prove that a classified menu is interactive by moving its
    /// highlight without submitting, then returning the fresh classified dialog.
    /// Text alone cannot distinguish a live menu from a transcript quoting one.
    fn verify_dialog_interactive(
        &self,
        session: &str,
        expected: &super::PaneDialog,
    ) -> Result<super::PaneDialog> {
        let _ = expected;
        bail!("verify_dialog_interactive is not supported by this Driver (session {session})");
    }

    /// Apply a validated set of original pane-option indices. Single-choice
    /// dialogs require exactly one target; multi-select dialogs toggle the
    /// checkbox delta and then activate their separate Submit row.
    fn select_dialog_options(
        &self,
        session: &str,
        dialog: &super::PaneDialog,
        targets: &[usize],
    ) -> Result<()> {
        let _ = (dialog, targets);
        bail!("select_dialog_options is not supported by this Driver (session {session})");
    }

    /// Launch (or, if already alive by name, leave running) a long-lived interactive
    /// session running `argv` in `cwd`, with `env` applied to its environment. Idempotent
    /// by name (a session already alive is left as-is and reported
    /// [`LaunchOutcome::AlreadyAlive`]), checks the engine binary is on PATH, re-checks
    /// liveness so an engine that crashes on startup surfaces, and binds the bare-`Ctrl+q`
    /// detach key.
    ///
    /// The error says whether an agent could have started
    /// ([`LaunchError::proven_not_started`]); its `Display` is the text callers show.
    /// Default `Err`s ("this driver can't launch interactive sessions") so a driver that
    /// hasn't opted in never silently no-ops, and as an ambiguous [`LaunchError::Probe`] so
    /// it never claims a proven outcome on a guess; [`TmuxDriver`](super::TmuxDriver) and
    /// `FakeDriver` override it.
    fn launch_interactive(
        &self,
        session: &str,
        cwd: &Path,
        argv: &[String],
        env: &ManagedEnv,
    ) -> std::result::Result<LaunchOutcome, LaunchError> {
        let _ = (cwd, argv, env);
        Err(LaunchError::Probe(format!(
            "launch_interactive is not supported by this Driver (session {session})"
        )))
    }

    /// Install the server-wide bare Ctrl+q detach binding used by pmtui's foreground attach.
    /// Default no-op for in-memory and non-tmux drivers.
    fn ensure_detach_key(&self) {}

    /// Attach the caller's current terminal to `session` until the client detaches or the
    /// session ends. The exit status is intentionally not interpreted: both outcomes return the
    /// dashboard to the human. Default `Err` keeps unsupported drivers from claiming an attach.
    fn attach_interactive(&self, session: &str) -> Result<()> {
        bail!("attach_interactive is not supported by this Driver (session {session})");
    }

    /// Discover the exact user-thread Codex rollout held open by a live session.
    /// `None` means no identity could be proven. The default deliberately knows
    /// nothing, so callers can refuse a destructive restart instead of guessing.
    fn codex_session_id(&self, _session: &str, _cwd: &Path) -> Result<Option<String>> {
        Ok(None)
    }

    /// Read the Claude conversation identity written by the fork process's
    /// injected `SessionStart` hook. The file is accepted only when it contains
    /// one UUID, so a malformed or stale hook result cannot publish a child.
    fn claude_session_id(&self, _session: &str, identity_file: &Path) -> Result<Option<String>> {
        let raw = match std::fs::read_to_string(identity_file) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(error).with_context(|| format!("read {}", identity_file.display()));
            }
        };
        let id = raw.trim();
        if !super::codex::is_uuid(id) {
            bail!(
                "{} does not contain one session UUID",
                identity_file.display()
            );
        }
        Ok(Some(id.to_string()))
    }

    /// Resize a session's window to `cols`x`rows`. pmtui calls this on the render tick to
    /// fit the DETACHED agent pane to the live preview area, so a wide terminal shows a
    /// wide transcript instead of tmux's 80-col create default. Best-effort: a dead/missing
    /// session is not worth an error (it will be sized when it next exists).
    ///
    /// SIDE EFFECT (why [`set_window_size_auto`](Driver::set_window_size_auto) exists):
    /// tmux flips the session's `window-size` to `manual` here, which disables
    /// resize-to-attached-client — so a human who then attaches (pmtui's `Enter`) would keep
    /// this preview size instead of their real terminal's. Callers MUST re-enable auto before
    /// attaching. Default no-op so non-tmux drivers ignore the fit.
    fn resize_window(&self, _session: &str, _cols: u16, _rows: u16) -> Result<()> {
        Ok(())
    }

    /// Re-enable tmux's automatic resize-to-attached-client (`window-size latest`) WITHOUT
    /// changing the current size — the counterpart to [`resize_window`](Driver::resize_window),
    /// called just before attaching so `Enter` shows the pane at the human's real terminal
    /// size rather than the preview's. Default no-op.
    fn set_window_size_auto(&self, _session: &str) -> Result<()> {
        Ok(())
    }

    /// Drop the pane's SCROLLBACK, keeping only the current visible screen. Called right after
    /// a [`resize_window`](Driver::resize_window): a full-screen TUI redraws by clearing, which
    /// pushes the pre-resize frame into scrollback, so a plain `resize` leaves a STACK of stale
    /// frames that a deep `capture-pane -S` then pulls back into the preview (the "multiple
    /// claude panels" a resize shows). Clearing history collapses the capture to the one live
    /// frame — the "repaint". Default no-op.
    fn clear_history(&self, _session: &str) -> Result<()> {
        Ok(())
    }

    /// How many tmux clients are attached to `session` right now. Distinguishes an
    /// IN-USE REPL (a human is attached) from a DETACHED-and-forgotten one, so the
    /// orphan-reap never kills a session someone is typing in. Default `Ok(true)` =
    /// "assume attached" = never reap (fail-safe).
    fn has_clients(&self, _session: &str) -> Result<bool> {
        Ok(true)
    }

    /// The wall-clock epoch the tmux session was CREATED (`#{session_created}`), or
    /// `None` if unknown/dead. Anchors orphan-reaping on the session's OWN age,
    /// independent of the on-disk marker (so a lost marker cannot wedge the poll).
    /// Default `Ok(None)` = "age unknown" = never reap (fail-safe).
    fn session_created(&self, _session: &str) -> Result<Option<Epoch>> {
        Ok(None)
    }

    /// Whether the session's pane is a CORPSE: its process exited but tmux kept the pane
    /// (`#{pane_dead}`, i.e. `remain-on-exit`). Must be consulted BEFORE a
    /// [`Driver::capture_tail`] is trusted, because a capture cannot tell: a dead pane still shows
    /// the last frame, and if that ends at a bare prompt [`classify_pane`](super::classify_pane)
    /// reports `Idle` and the harness types nudges at a process that is gone. (An EMPTY capture
    /// misreads the other way — conservative `Busy`, then the 30-minute stall backstop.)
    ///
    /// Default `Ok(false)` = never escalate on a guess, like the other probes here.
    fn pane_dead(&self, _session: &str) -> Result<bool> {
        Ok(false)
    }

    /// Whether the session's pane is sitting in a tmux MODE (`#{pane_in_mode}`) — in practice
    /// COPY-MODE, left behind when a human scrolls back and detaches without pressing `q`.
    ///
    /// The probe [`Driver::send_keys`] MUST consult, because copy-mode SILENTLY DESTROYS a nudge.
    /// Measured on tmux 3.6a against a `cat` pane recording what reaches the pty: `paste-buffer`
    /// exits 0 and the text lands, then the following `send-keys Enter` is swallowed by the
    /// copy-mode key table and no newline ever reaches the pty — of a two-line payload the pty saw
    /// 19 of 34 bytes and nothing was submitted. With an `-X cancel` first, all 34 arrive. Both
    /// calls return success, so `JobScheduler::nudge` reads the nudge as delivered and clears
    /// `pending_context`: a human's parked answer is gone and autopilot "does nothing". Every
    /// production nudge takes this path, because `loop_nudge_prompt` is multi-line.
    ///
    /// Default `Ok(false)` ("assume not in a mode") so a driver without the probe behaves exactly
    /// as before it existed — the same fail-safe direction as the other probes here.
    fn pane_in_mode(&self, _session: &str) -> Result<bool> {
        Ok(false)
    }
}

/// What a done-signal file currently says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoneSignal {
    /// File does not exist yet.
    Absent,
    /// File exists but is empty/whitespace — a partial write mid-rename, not done.
    Pending,
    /// File exists but does not hold an integer — corrupt (e.g. ENOSPC left a
    /// half-written signal). The step's true fate is unknowable; treat as a crash.
    Corrupt,
    /// A parsed exit code.
    Code(i32),
}

/// Observe a launched step, combining the done-signal and liveness.
///
/// Robust to a corrupt/empty done-signal: a present-but-unparseable signal is
/// reported as [`Observation::Orphaned`] (never a hard error), so a step that
/// finished but left a garbage signal still routes through failure/retry/`Stuck`
/// rather than wedging the project. `read_done_signal` only `Err`s on a genuine
/// I/O fault, and the scheduler's timeout check runs independently of `observe`.
pub fn observe(driver: &dyn Driver, handle: &StepHandle) -> Result<Observation> {
    match read_done_signal(&handle.done_signal)? {
        DoneSignal::Code(code) => return Ok(Observation::Completed { exit_code: code }),
        DoneSignal::Corrupt => return Ok(Observation::Orphaned),
        DoneSignal::Absent | DoneSignal::Pending => {}
    }
    // ONE CONNECTION, AND ONLY A MATCHING IDENTITY MAY SPEAK FOR THIS LAUNCH. `observe_server`
    // replaces `is_alive` rather than joining it: `has-session` answers `Ok(false)` for an
    // unreachable socket and for a finished session alike, and a second probe would be a second
    // observation that could overturn the first. `handle.server` is what this launch's own
    // `new-session` reported, so the comparison needs nothing from upstream and no extra call.
    //
    // A REPLACEMENT LISTING THE SESSION ABSENT IS DEFINITIVE ONLY ABOUT ITSELF (`pmtui-codex`), so a
    // mismatch, a missing identity on either side, a server that did not answer, and a probe that
    // could not run all mean "ask again", never "gone".
    //
    // A done-FILE I/O fault still propagates as `Err` and is NOT folded in here: the caller tells
    // those apart, reporting an unreadable signal rather than retrying.
    // → `docs/decisions.md`, "silence is not an orphan".
    let present = match driver.observe_server(&handle.session) {
        Ok(ServerAnswer::Answered {
            identity: Some(answered),
            present,
        }) => match handle.server.as_deref() {
            Some(launched) if !answered.is_empty() && answered == launched => Some(present),
            _ => None,
        },
        Ok(_) | Err(_) => None,
    };
    if present == Some(true) {
        return Ok(Observation::Running);
    }
    // Re-read before answering either way, so a wrapper exit that landed DURING the tmux call wins
    // immediately — it is the launch's own proof and outranks anything a server said about it.
    match read_done_signal(&handle.done_signal)? {
        DoneSignal::Code(code) => Ok(Observation::Completed { exit_code: code }),
        // Its own server answered and the session is not there.
        _ if present == Some(false) => Ok(Observation::Orphaned),
        _ => Ok(Observation::CannotObserveYet),
    }
}

/// Read a done-signal file. Only a genuine I/O fault is an `Err`; a
/// missing/empty/corrupt file maps to a [`DoneSignal`] variant so callers never
/// abort on bad content.
pub fn read_done_signal(path: &Path) -> Result<DoneSignal> {
    match std::fs::read_to_string(path) {
        Ok(s) => {
            let t = s.trim();
            if t.is_empty() {
                Ok(DoneSignal::Pending)
            } else {
                match t.parse::<i32>() {
                    Ok(code) => Ok(DoneSignal::Code(code)),
                    Err(_) => Ok(DoneSignal::Corrupt),
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DoneSignal::Absent),
        Err(e) => Err(e).with_context(|| format!("read done-signal {}", path.display())),
    }
}
