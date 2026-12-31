//! `App` — everything the dashboard knows between two frames, and the constructor
//! that fills it from disk. Its behaviour is split into one `impl App` block per
//! concern in the sibling modules; this file holds only the state they all share, so
//! there is exactly one place to read what a field means.

mod autopilot;
mod board;
mod create;
mod decisions;
pub(crate) mod drain;
mod enter;
pub(crate) mod forking;
mod lifecycle;
pub(crate) mod naming;
pub(crate) mod needy_notify;
mod pmd;
mod prompts;
pub(crate) mod refresh;
pub(crate) mod remote_ops;
mod rename;
mod replies;
pub(crate) mod schedule;
pub(crate) mod scroll;
mod sending;
mod spawn_harvest;
mod spawn_phases;
pub(crate) mod spawning;
mod switching;
pub(crate) mod updates;

use crate::*;

pub(crate) use board::{board_column, board_lane_message_applies};
pub(crate) use create::{
    NewSession, StandardStart, fresh_launch_bytes, reserve_new_session, with_initial_prompt,
};
#[cfg(test)]
pub(crate) use create::{initial_launch_bytes, project_id_base};
#[cfg(test)]
pub(crate) use forking::cleanup_unstaged_fork;
pub(crate) use forking::{fork_refusal, start_refusal, start_refused};
#[cfg(test)]
pub(crate) use refresh::session_work_summary;
pub(crate) use remote_ops::{Delegation, FarDirCompletion};
#[cfg(test)]
pub(crate) use spawning::tmux_program;
pub(crate) use spawning::{SpawnBroker, job_worktree};
pub(crate) use switching::switch_matches;

/// WHICH ROW, ON WHICH MACHINE — `(host, id)`. The only safe way to name a row: an id is unique
/// within ONE registry and a remote row brings its own, so `position(|v| v.id == id)` took the
/// FIRST match and a click or a quick-switch landed on the local session of that name. `refresh`
/// keeps the selection by this same pair. See `docs/decisions.md`.
pub(crate) type RowKey = (Option<String>, String);

/// How [`App`] gets a driver for ANOTHER private tmux server, by socket name. A named type because
/// clippy calls the closure's own one very complex, and because a test replaces it.
pub(crate) type DriverForSocket = Box<dyn Fn(&str) -> Box<dyn Driver>>;

/// How a dispatched delegated write actually runs — the ONE seam between "this blocks on ssh" and
/// "this happens now".
///
/// Production hands the job to a thread, which is the whole point: the keys stop waiting. A TEST
/// runs it INLINE, so a dispatch and its answer are one step and nothing depends on a thread
/// finishing within a timeout. This repo has lost CI runs to timing-dependent locks three times;
/// a seam is cheaper than a fourth.
pub(crate) type SpawnWrite = Box<dyn Fn(Box<dyn FnOnce() + Send + 'static>)>;

/// The production [`SpawnWrite`]: a detached thread, so a stalled ssh cannot reach the render loop.
pub(crate) fn spawn_write_on_a_thread(job: Box<dyn FnOnce() + Send + 'static>) {
    std::thread::spawn(job);
}

/// The production [`DriverForSocket`]: a real driver pinned to `socket`.
///
/// A NAMED FUNCTION rather than a closure in the constructor, because every test replaces the
/// factory with a fake, so a closure there is a function nothing ever calls — which the per-file
/// coverage gate reports, correctly, as untested production code. Constructing a `TmuxDriver`
/// contacts no server, so `the_default_driver_factory_pins_the_socket_it_is_asked_for` can call
/// this directly.
pub(crate) fn tmux_driver_for_socket(socket: &str) -> Box<dyn Driver> {
    Box::new(TmuxDriver::with_socket(socket))
}

pub(crate) struct App {
    pub(crate) registry_path: PathBuf,
    pub(crate) socket: String,
    pub(crate) projects: Vec<ProjectView>,
    pub(crate) selected: usize,
    pub(crate) mode: UiMode,
    /// Task inspector visibility while `mode == Board`.
    pub(crate) board_detail_open: bool,
    /// Board-native create keeps the Task view behind the form and returns to
    /// it after cancel or successful creation.
    pub(crate) return_to_board_after_create: bool,
    /// Board-native Message keeps the Task view and inspector as its shell.
    pub(crate) return_to_board_after_send: bool,
    /// What the last `install.sh --check` said, for the Settings `Updates` row.
    ///
    /// In-memory and starting at `Unchecked`: opening Settings must not reach the network, where a
    /// stalled request is indistinguishable from a frozen dashboard. The human asks, and the answer
    /// then lives until they ask again.
    pub(crate) update_status: crate::update::Status,
    /// The installer's own version marker from that check, shown only when it DISAGREES with the
    /// running binary — which is precisely the state a dev symlink leaves behind.
    pub(crate) update_installed: Option<String>,
    /// A requested `install.sh --check`, run AFTER the frame that announces it.
    ///
    /// The check blocks the event loop — it is two lines nobody needs to watch, so it does not earn
    /// a terminal handoff — and `install.sh` bounds it at ten seconds per attempt. On a blackholed
    /// network that is long enough to look like a dashboard that has stopped, so the keypress only
    /// says "checking…" and the loop draws that before blocking.
    pub(crate) pending_check: bool,
    /// A requested installer run, drained by `drain_terminal_requests`. The installer gets the real
    /// terminal either way: it is slow, prints a lot, and may ask something.
    pub(crate) pending_install: Option<crate::update::InstallerRun>,
    /// Set by a SUCCESSFUL update: the binaries on disk are new and this process is not.
    ///
    /// A new binary is not a new process, so telling the human "restart pmtui" left them to finish
    /// the job by hand — and left `pmd` running the old code besides (user: *"after install we would
    /// need to refresh pmtui and pmd too"*). Draining this restarts both.
    pub(crate) pending_relaunch: bool,
    /// The pmtui this process re-executes to pick up a new build, resolved ONCE at startup.
    ///
    /// A field for the same reason as [`App::installer_path`]: a test cannot be allowed to `exec`
    /// the test binary, so the path is injected and pointed somewhere that fails.
    ///
    /// `pmd` is NOT restarted from here. Every `pmd` watches its own executable and replaces itself
    /// (`agent_manager::selfexec`), which covers the daemons this dashboard never started as well
    /// as its own — and one mechanism cannot race the other.
    pub(crate) relaunch_exe: std::path::PathBuf,
    /// Where a REPAIR fetches the published installer from, when it is not derived from the one on
    /// disk. Resolved once at startup from `$PMTUI_REPAIR_URL`, which is how a test points the fetch
    /// at a local `file://` copy instead of the network.
    pub(crate) repair_url: Option<String>,
    /// The `install.sh` this dashboard would run, resolved from the environment ONCE at startup.
    ///
    /// A field rather than a lookup at each use because edition 2024 forbids `set_var` in tests: a
    /// function that reads `$XDG_DATA_HOME` cannot be driven by one, so the path is injected here
    /// exactly as `claude_home`/`codex_home` are elsewhere.
    pub(crate) installer_path: std::path::PathBuf,
    /// Board-native Answer keeps the Task view behind the decision surface.
    pub(crate) return_to_board_after_answer: bool,
    /// Board-native quick switching keeps the Task projection behind the search
    /// and returns to it after selection or cancellation.
    pub(crate) return_to_board_after_switch: bool,
    /// Board-origin lifecycle/settings actions return to Task view after their
    /// existing confirmation or edit surface completes.
    pub(crate) return_to_board_after_action: bool,
    /// The exact stop that opened the answer overlay, read back through [`App::answering_stop`].
    ///
    /// Every production path into `UiMode::Answering` sets it: `begin_answer`'s remote and local
    /// arms, and `submit_answer`'s three `NeedText`/contended reopens.
    /// shortcut: kept OUTSIDE `UiMode` so the ~35 test sites that build the mode by hand stay
    /// lightweight, which is also why `answering_stop` needs a `None` arm at all. Move it into
    /// `UiMode::Answering` when a path that forgets to set it ever reaches production — the field
    /// then cannot be forgotten, and the fallback goes with it.
    pub(crate) answering_stop_id: Option<String>,
    /// The LATEST status line, shown on the keybar. Still a single string because ~50 sites assign it
    /// directly; the history lives in the log FILE, which [`App::record_status`] appends to.
    pub(crate) status: String,
    /// The status text the keybar last drew and WHEN it first saw it, so an old status can yield
    /// its room without stamping every one of those sites (`render::keybar::status_is_stale`).
    pub(crate) status_seen: std::cell::RefCell<(String, std::time::Instant)>,
    /// Where the status log is written — `<registry dir>/pmtui.log`, per [`status_log::log_path`].
    ///
    /// The log used to be a bounded `Vec<String>` drawn in a ` STATUS ` pane below the session list.
    /// The pane spent rows the list wanted, never appeared below `WIDE_W` columns, kept only the
    /// newest twenty lines and died with the process; the human asked for *"a better way to view the
    /// log itself"* and chose a file. A PATH on `App` rather than a global, so a scratch dashboard
    /// logs beside its own scratch registry instead of into the human's real log.
    pub(crate) status_log: PathBuf,
    /// The last line [`App::record_status`] wrote, so a status that simply persists across frames is
    /// not appended once per frame. Replaces reading the tail of the old in-memory log.
    pub(crate) last_logged: Option<String>,
    /// Where the dashboard's own preferences live — `<registry dir>/pmtui.json`.
    pub(crate) settings_path: PathBuf,
    /// The preferences in force, as last loaded or saved.
    pub(crate) settings: crate::settings::Settings,
    /// One queued ssh attach to a remote session, drained by the run loop with the real
    /// terminal — the remote twin of `pending_attach_loop`.
    pub(crate) pending_remote_attach: Option<remote_ops::RemoteAttach>,
    /// A queued installer run per configured host, drained by the run loop with the real
    /// terminal — the fleet twin of `pending_install`.
    pub(crate) pending_remote_update: Option<remote_ops::RemoteUpdate>,
    /// Other dashboards' sessions, polled over ssh off the render thread.
    ///
    /// Fixed for the process, like [`Self::themes`]: the poll threads are started once from
    /// `settings.hosts`, so adding a host needs a restart. A dashboard with no hosts configured
    /// starts no threads and opens no connections.
    pub(crate) remote: agent_manager::remote::RemoteFleet,
    /// Every theme the Settings view can offer, built ONCE at startup.
    ///
    /// Fixed for the process so `UiMode::Settings`'s cursor keeps meaning the same row between the
    /// keypress that moves it and the frame that draws it — the same reason the session list commits
    /// by id rather than by index.
    pub(crate) themes: Vec<agent_manager::theme::ThemeChoice>,
    /// How far back the session detail's transcript is scrolled, in lines. `0` = the tail.
    pub(crate) detail_scroll: usize,
    pub(crate) should_quit: bool,
    /// Nonce recorded beside the held pmtui singleton lock. A matching takeover request asks this
    /// exact dashboard instance to exit cleanly; stale requests for prior owners are ignored.
    pub(crate) dashboard_owner_nonce: Option<String>,
    /// Set only by [`App::headless`]: the spawn broker needs no dashboard singleton here.
    pub(crate) brokers_without_ui: bool,
    /// Set by the Ctrl+E handler on the Goal field; performed by `run()` (it
    /// suspends/restores the terminal around the editor).
    pub(crate) pending_brief_edit: Option<BriefEdit>,
    /// Set by `Ctrl+E` in the inline directive field (`i`); performed by `run()`, which owns
    /// the tty the editor needs — the directive twin of `pending_brief_edit`. Applied through
    /// the atomic `apply_directive_edit`, so a concurrent decider consult never reads a
    /// half-written `directive.md`.
    pub(crate) pending_directive_edit: Option<DirectiveEditReq>,
    /// Set by `Ctrl+E` in the send field (`s`); performed by `run()`, which owns the tty
    /// the editor needs. Both routes to a send — inline and editor-composed — converge on
    /// `App::deliver`, so there is one place bytes reach a pane.
    pub(crate) pending_send: Option<SendReq>,
    /// Initial Standard messages eligible for one same-process retry because the
    /// immediate create launch returned an error. Successful launches never enter this
    /// map, so a later fresh Codex terminal cannot replay launch provenance.
    pub(crate) initial_message_retries: std::collections::HashMap<String, String>,
    /// Unsent composer text, keyed by the session that owns it. Dashboard-local only:
    /// drafts survive selection changes but are never written into project state.
    /// Unsent composer text, keyed by [`RowKey`]. BY THE PAIR because a draft written for one
    /// machine was loaded into a send aimed at the other: `s` on the devbox row popped the local
    /// namesake's text. Measured; see `docs/decisions.md`.
    pub(crate) message_drafts: std::collections::HashMap<RowKey, Composer>,
    /// REMOTE SENDS DISPATCHED AND NOT YET ANSWERED, shared with the threads running them.
    ///
    /// `s` carries prose a human typed, so the composer and its draft are held until something says
    /// the far host took it. → `docs/decisions.md`, "a remote send is dispatched, and only its own
    /// answer spends it".
    pub(crate) sending_messages: std::sync::Arc<
        std::sync::Mutex<std::collections::BTreeMap<sending::SendKey, sending::SendSlot>>,
    >,
    /// DELEGATED WRITES DISPATCHED AND NOT YET ANSWERED, shared with the threads running them.
    ///
    /// ONE registry for every kind, told apart by [`schedule::WriteKey::kind`]: a second map per
    /// verb family would mean a second drain, a second duplicate-gate and a second place for the
    /// "answer only reports once" rule to be got wrong.
    /// → `docs/decisions.md`, "a delegated write runs off the render thread, under a key".
    pub(crate) sending_writes: std::sync::Arc<
        std::sync::Mutex<std::collections::BTreeMap<schedule::WriteKey, schedule::WriteSlot>>,
    >,
    /// The submission tag of the send the OPEN composer made, if it made one.
    ///
    /// The composer is closed by an answer ONLY when this matches. A row and the typed bytes
    /// cannot identify a submission: `pmtui-codex` closed the wrong composer with both, by
    /// retyping an identical message into a reopened one.
    pub(crate) send_submission: Option<u64>,
    /// Mints [`App::send_submission`]. Monotonic for the dashboard's life, so no answer can be
    /// confused for a later submission.
    pub(crate) next_send_tag: u64,
    /// Cross-host replies already typed into a pane, by `collect::delivery_key`.
    ///
    /// DASHBOARD-SIDE BY CONSTRUCTION: an ack only goes out once the text is in a pane, so only
    /// this process can know. Keyed on `(host, token, at, body)` and never the token alone — the
    /// far outbox names its file after the token, so a peer replying twice under one token
    /// overwrites the first, and a token-keyed set would lose the second silently. That is the
    /// defect the far side's own cache had; see `docs/decisions.md`.
    ///
    /// IT DIES WITH THE PROCESS, and a restart inside the ack's two-second window therefore types
    /// one reply into the pane TWICE. Deliberate: the durable record is the far outbox, so the only
    /// two options are a duplicate turn and a lost one, and an agent re-reading a peer's answer
    /// costs a turn while losing it costs the conversation. Persisting it would need a file that
    /// outlives the invitation it belongs to.
    pub(crate) delivered_replies: std::collections::HashSet<String>,
    /// A request to drop into a real interactive `claude`/`codex` REPL on a parked
    /// agent-loop session's conversation (the on-demand chat), set by the Enter
    /// handler when the session has a `conversation_id` and no wake is in flight;
    /// drained by `run()` with the same terminal suspend/restore as `pending_attach`.
    /// `chat()` writes the per-session chat marker (so the daemon defers its wakes
    /// while attached). SURVIVE: the marker is cleared ONLY when the REPL is confirmed
    /// dead (`is_alive == Ok(false)`); on a detach (session still alive) or an unknown
    /// probe (`Err`) the marker is KEPT so the poll keeps deferring on the live session.
    pub(crate) pending_chat: Option<ChatReq>,
    /// A request to CREATE-and-chat a never-woken claude session's conversation,
    /// set by the Enter handler when it won the free `driver.lock` (pmd is not
    /// driving); drained by `run()` via `create_chat()`. Carries the held lease so
    /// creation stays fenced through the whole REPL.
    pub(crate) pending_create_chat: Option<CreateChatReq>,
    /// A request to ATTACH the daemon's ALREADY-RUNNING persistent `pmloop-` agent
    /// session (Slice 1). Set by the Enter handler when that session is alive, drained
    /// by `run()` via `attach_loop()` with the SAME terminal suspend/restore as
    /// `pending_chat` but WITHOUT launching. `attach_loop` holds `input.lock` and
    /// attach intent for the handoff so pmd cannot select/nudge during the race;
    /// pmd still owns the session's lifecycle.
    /// This supersedes the chat/create/wait routing whenever the loop session lives, so
    /// a second `claude --resume` on the same conversation can never collide with it.
    ///
    /// `(id, session)` — THE ROW IT WAS QUEUED FOR, not only the pane. The drain runs a frame
    /// later and used to re-derive the id from the live SELECTION, so a `j` or a `refresh` clamp
    /// in between made the attach take a DIFFERENT session's `input.lock` and write its
    /// attach-intent marker while handing the terminal to the queued pane — leaving the pane the
    /// human was typing in unlocked for pmd. `pending_create_chat` beside it carries its own
    /// label for the same reason. See `docs/decisions.md`.
    pub(crate) pending_attach_loop: Option<(String, String)>,
    /// A fork `f` asked for. It runs at the start of the next frame's input drain, after that
    /// frame drew the "forking" status, because the fork blocks the dashboard while it waits for
    /// the child's identity. The `bool` returns to the Task Board the key came from.
    ///
    /// IT CARRIES THE ROW, like `pending_attach_loop`: the queue and the run are a frame apart and
    /// `refresh` clamps the selection onto a neighbour when the source leaves the listing — and
    /// local rows sort first, so the LOCAL NAMESAKE is where it lands. `fork_selected` re-read the
    /// selection and would then take the local branch, forking THIS machine's conversation into a
    /// new local row, worktree and branch. The action-level gate could not catch it: it asked the
    /// NEW selection. See `docs/decisions.md`.
    pub(crate) pending_fork: Option<(RowKey, bool)>,
    /// An ARMED auto-open: the session id of a never-woken session pmtui could not
    /// create itself (pmd already holds the lease, or codex, which only creates on a
    /// wake). Each `refresh` re-reads that session's ledger and, the instant it is
    /// cleanly chattable, drops the human into the resume `chat()` path (or, if it
    /// parked Blocked, disarms and points at `a`). Disarmed on navigation.
    pub(crate) pending_first_chat: Option<String>,
    /// How many more idle drains a BOUNDED arm may spend before it gives up.
    ///
    /// `None` = unbounded, which is every arm that existed before this slice (the
    /// Standard lease-keyed `Arm`, and codex — whose id is captured only after a first
    /// wake COMPLETES, so a bound there would disarm a legitimately slow wake; codex
    /// stays second-class and unregressed).
    ///
    /// `Some(n)` is set only by the Autopilot Enter, where a pinned id is a ~one-sweep
    /// event: `ensure_session` persists the id and parks `Monitoring` in ONE save. So if
    /// `n` drains pass with nothing pinned, the daemon we ensured is not actually driving
    /// (it died during boot, or it is sweeping a different registry) and the encouraging
    /// status has become a lie. Disarm with an honest one instead. Deliberately NOT a
    /// re-ensure loop — one Enter, one ensure.
    pub(crate) armed_drains_left: Option<u32>,
    /// Last max-scroll computed by the active scrolling surface: Wake, Audit, Help, or Answer.
    /// Only one is on screen at a time, so one cell serves all of them. Interior-mutable so
    /// rendering can publish real geometry for keyboard and mouse clamps. Sentinel `usize::MAX`
    /// means the first frame has not measured a ceiling yet.
    pub(crate) scroll_max: std::cell::Cell<usize>,
    /// Actual first row rendered in the Answer overlay's scrolling body. Option navigation may
    /// temporarily request cursor-follow with a sentinel, so wheel/Page handling reads this
    /// concrete position before returning to ordinary absolute scrolling.
    pub(crate) answer_scroll_top: std::cell::Cell<usize>,
    /// Last daemon-liveness observation + WHEN it was taken, reused for
    /// [`DAEMON_PROBE_TTL`]. Interior-mutable for the same reason as `scroll_max`:
    /// `render` takes `&App`, and the status bar is what needs the answer. `None` =
    /// never probed (or deliberately invalidated — see [`App::restart_daemon_watch`]).
    pub(crate) daemon_live: std::cell::Cell<Option<(std::time::Instant, DaemonLive)>>,
    /// How many CONSECUTIVE fresh `Down` samples the probe has returned. Advanced only
    /// when a probe actually runs (never by a cache hit), so it measures TIME with
    /// [`DAEMON_PROBE_TTL`] granularity rather than frames. Read by
    /// [`armed_wait_decision`]; reset by any non-`Down` sample and by
    /// [`App::restart_daemon_watch`].
    pub(crate) daemon_down_streak: std::cell::Cell<u32>,
    /// The `pmd` processes THIS pmtui spawned, kept so they can be REAPED: `Command::spawn` makes
    /// pmd our child, and an unwaited child stays a zombie for our whole life (`r` stops one every
    /// press, so a restart left a `[pmd] <defunct>` behind). A pmd we did not spawn is not our
    /// child (init reaps it), so only our own handles are tracked.
    pub(crate) spawned_pmd: std::cell::RefCell<Vec<std::process::Child>>,
    /// The tmux driver pmtui reaches a persistent agent's LIVE PANE through — for the
    /// preview's capture, and (since `s`) for one human-triggered `send_keys`.
    ///
    /// Production wires a [`TmuxDriver`] on the SAME `--socket` server as `pmd`
    /// and `attach`, so the pane pmtui shows is the one the daemon is driving.
    /// Boxed only so the render path has a seam a test can inject a fake through
    /// (`render` takes `&App`, so the driver has to live here).
    ///
    /// It was named `agent_tmux` and its doc comment promised "READ-ONLY by
    /// construction … never `send_keys`". `s` breaks that promise, so the name and the
    /// comment changed in the same commit rather than being left to lie. What is still
    /// true: pmtui NEVER calls `terminate` here, and never writes the ledger.
    pub(crate) agent_tmux: Box<dyn Driver>,
    /// A driver for ANOTHER private tmux server, by socket name.
    ///
    /// A child outlives the dashboard that staged it, and so does its tmux server, so the next
    /// dashboard to take the broker lease must probe the socket the child's RECEIPT names rather
    /// than its own — `is_alive` on the wrong socket answers `Ok(false)` rather than failing.
    /// Injected for the same reason as [`super::spawning::SpawnBroker::now_ms`]: a test replaces it
    /// instead of standing up a second real tmux server.
    pub(crate) driver_for_socket: DriverForSocket,
    /// How a dispatched delegated write runs. See [`SpawnWrite`].
    pub(crate) spawn_write: SpawnWrite,
    /// Last max-scroll the DETAIL transcript rendered with, for clamping — the same interior-mutable
    /// arrangement, and the same reason, as [`App::scroll_max`].
    pub(crate) detail_max: std::cell::Cell<usize>,
    /// Where the panes were drawn on the LAST frame, so a mouse event can be routed to the one
    /// under the pointer. Interior-mutable and written by `render` (which takes `&App`) for the same
    /// reason the scroll maxima are: geometry is decided while drawing, and the run loop reads it a
    /// moment later. All-zero until the first frame, and the loop always draws before reading input.
    pub(crate) panes: std::cell::Cell<PaneRects>,
    /// Dedupe for the agent-pane FIT (see [`App::fit_agent_pane`]): the `(row id, cols, rows)`
    /// last pushed to tmux via `resize_window`. The render tick reflows the detached pane to
    /// the live preview size, but only shells out to tmux when this tuple CHANGES — so a
    /// steady dashboard forks nothing and a window-drag forks a handful. Interior-mutable for
    /// the same reason as `panes`: it is decided while drawing, from `&App`. `None` = "not
    /// fit yet / forget the last fit", which forces the next render to re-apply it.
    pub(crate) agent_pane_fit: std::cell::RefCell<Option<(String, u16, u16)>>,
    /// The working-vs-idle CONFIRMATION GATE for managed rows: session id → `(last idle
    /// fingerprint, consecutive stable-Idle count)`. The rule itself is `refresh`'s — see
    /// `idle_gate_step` there. Rebuilt fresh each refresh, so it cannot leak closed sessions.
    pub(crate) idle_gate: std::collections::HashMap<String, (u64, u32)>,
    /// Which sessions were ALREADY needing the human at the last refresh, so a notification
    /// fires once per transition rather than once per frame. `None` until the first refresh
    /// has recorded them — see [`needy_notify::newly_needy`].
    pub(crate) needy_notified: Option<std::collections::HashSet<RowKey>>,
    /// How a "this session needs you" notification leaves the process. Boxed for the same
    /// reason as [`App::agent_tmux`]: production writes OSC 777 to the real terminal, and a
    /// test needs to read back what would have been sent.
    pub(crate) notifier: Box<dyn agent_manager::escalation::Notifier>,
    /// Override for claude's config home, so [`App::start_undriven_session`]'s
    /// resume-vs-create probe ([`job_engine::claude_conversation_exists`]) can be pointed at
    /// a scratch `projects/` in a unit test instead of the real `$HOME/.claude`. `None` in
    /// production (the daemon's own `set_claude_home` mirror) ⇒ `CLAUDE_CONFIG_DIR` ⇒
    /// `$HOME/.claude`, the same precedence the daemon uses.
    pub(crate) claude_home: Option<PathBuf>,
    /// The canonical `pmtui` executable every terminal this dashboard launches names as
    /// `PMTUI_BIN` ([`App::managed_env`]), or `None` to omit it. Resolved once at startup
    /// from [`tmux::pmtui_bin_for_current_process`]; a unit test sets it directly.
    pub(crate) pmtui_bin: Option<PathBuf>,
    /// The PER-SESSION review watermark for the DECISION LANE (`v`): `(host, id)` → the instant the
    /// human last opened THAT session's decision log, so the view can draw its "new since you last
    /// looked" divider against the right session.
    ///
    /// KEYED BY THE ROW, not by the id. `v` reaches a remote row now, and two machines can hold one
    /// id: an id-only key let a look at the local `alpha` stamp the watermark the far `alpha` reads,
    /// so the divider and its count came from the wrong row's last look — in both directions. A
    /// CACHE KEY is on the list of places that rule covers. Found by review. In-memory (resets each launch) — see the `app`
    /// `decisions` module; a durable, cross-restart watermark is a deliberate follow-up, kept off
    /// the single-writer ledger pmtui must never touch.
    pub(crate) decisions_seen: std::collections::HashMap<RowKey, Epoch>,
    /// The audit `v` fetched for a REMOTE row, keyed by the `(host, id)` it was fetched FOR.
    /// CLEARED when the overlay closes, so one far session's history is not held for the session.
    ///
    /// A remote row has no ledger on this machine, so the overlay cannot read one: the owning host
    /// answers `pmtui session --audit` and this holds that answer for as long as the overlay is
    /// open. KEYED, because the key is what proves the document belongs to the row being drawn —
    /// two machines can hold the same id, and an unkeyed stash would draw one machine's decisions
    /// under the other's title. Fetched on the KEYPRESS, never on the poll.
    pub(crate) remote_audit: Option<(RowKey, agent_manager::view::SessionAudit)>,
    /// The ONE far directory completion in flight: `(host label, text, answer)`. One at a time, so
    /// fast typing costs one ssh per answer rather than one per key; a stale answer is dropped by
    /// `CreateForm::apply_far_completion` and the current text is asked next.
    pub(crate) far_dir_completion: Option<FarDirCompletion>,
    /// A row `n` created on ANOTHER host, selected by `refresh` once a poll lists it. Dropped when
    /// the human selects a row first, so a slow poll never pulls the cursor away from their pick.
    pub(crate) select_when_listed: Option<RowKey>,
    /// The `3 Scheduler` view: this machine's cached entries, every configured host's last answer,
    /// the cursor and the open overlay. Its rows are keyed by OWNER — `(ssh target, registry, entry
    /// id)` — for `RowKey`'s reason: two machines mint the same `sched-<nanos>`.
    /// → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task".
    pub(crate) schedule: schedule::ScheduleView,
    /// CLICK-to-select map for the SESSIONS list: each entry is `(absolute terminal row, index into
    /// projects)` for a row the LAST frame drew. Rebuilt by [`render_sessions`] every frame from the
    /// list's own scroll offset (so it survives scrolling), and interior-mutable for the same reason
    /// as [`App::panes`] — geometry is decided while drawing (`render` takes `&App`) and the run loop
    /// reads it a moment later. Header/blank rows map to nothing; empty until the first frame. A
    /// left-click over the sessions pane finds its row here and selects it via `move_sel`.
    pub(crate) row_hits: std::cell::RefCell<Vec<(u16, usize)>>,
    /// CLICK-to-select map for the Settings theme list, in the same `(absolute terminal row, index)`
    /// shape as [`App::row_hits`] and rebuilt from the list's own scroll offset every frame.
    ///
    /// A click SELECTS, exactly as it does in the session list; applying stays on Enter, because a
    /// pointer that repainted the whole dashboard on the way past the list would be the one thing
    /// this view is built not to do.
    pub(crate) settings_hits: std::cell::RefCell<Vec<(u16, usize)>>,
    /// Visible create-form summary rows from the last frame. Clicking one focuses
    /// that field without changing its value.
    pub(crate) create_hits: std::cell::RefCell<Vec<(Rect, usize)>>,
    /// Visible, fitted keybar chips from the last frame, carrying the exact key
    /// event their keyboard twin uses.
    pub(crate) key_hits: std::cell::RefCell<Vec<KeyHit>>,
    /// Persistent top-level Switch/Session/Task/New controls.
    pub(crate) top_hits: std::cell::RefCell<Vec<KeyHit>>,
    /// Clickable title of the selected preview. The transcript body is deliberately
    /// not an attach target.
    pub(crate) preview_attach_hit: std::cell::Cell<Rect>,
    /// Dormant composer shelf; clicking it routes through the ordinary `s` handler.
    pub(crate) composer_hit: std::cell::Cell<Rect>,
    /// Visible quick-switch result rows from the last frame. Each value is a position
    /// in the currently filtered result list and commits through the same method as Enter.
    pub(crate) switch_hits: std::cell::RefCell<Vec<(Rect, usize)>>,
    /// Visible Board cards keyed by stable session id. Rebuilt every frame so
    /// pointer selection cannot commit through a stale project index.
    /// Card click targets, each naming its row by [`RowKey`].
    pub(crate) board_hits: std::cell::RefCell<Vec<(Rect, RowKey)>>,
    /// Visible Task columns, used to route mouse-wheel card navigation.
    pub(crate) board_column_hits: std::cell::RefCell<Vec<(Rect, BoardColumn)>>,
    /// First visible lane of the last Board frame, and each lane's first visible card. Kept like
    /// a list scroll offset: render moves a window only when the selection leaves it, so a lane
    /// or card under the pointer stays there while the wheel or a click selects inside it.
    pub(crate) board_column_start: std::cell::Cell<usize>,
    pub(crate) board_lane_offsets: std::cell::Cell<[usize; BoardColumn::ALL.len()]>,
    /// Cached PREVIEW capture — `(selected id, scroll depth, driven?, when captured, the log)` — so
    /// the autopilot rainbow can animate at ~8fps without re-forking `tmux capture-pane` on every
    /// draw. `render_preview` reuses it while the selected row, scroll AND driven-tier are unchanged
    /// (the tier decides the placeholder text, so a fresh `m` must not read the stale one) AND it is
    /// younger than `PREVIEW_CAPTURE_TTL`; otherwise it re-captures. Interior-mutable like
    /// `agent_pane_fit`: decided while drawing, from `&App`. `None` until the first preview draw.
    pub(crate) preview_capture: std::cell::RefCell<Option<PreviewCapture>>,
    /// PER-ENGINE model catalog, discovered lazily and cached — the pick list the [`ModelPicker`]
    /// offers. Filled by [`App::models_for`] the first time an engine's picker opens (one
    /// `available_models` discovery pass per engine per launch), so the render path reads it without
    /// ever doing discovery I/O. Unrecoverable misses are empty and render as "(default) only".
    pub(crate) model_catalog: std::collections::HashMap<Engine, Vec<ModelInfo>>,
    /// The spawn broker's requests in flight and its clock: see the `app` `spawning` module.
    pub(crate) spawn: SpawnBroker,
}

/// The last-drawn rectangle of each pane, so a MOUSE wheel can be routed to the pane under the
/// pointer. `Rect::ZERO` means "not on screen this frame" — the detail pane in the narrow layout —
/// and a zero rect hit-tests false, so a wheel there simply does nothing rather than scrolling a pane
/// the human cannot see.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PaneRects {
    pub(crate) sessions: Rect,
    pub(crate) detail: Rect,
}

impl PaneRects {
    /// Which pane covers `(x, y)`, if any — used to route a mouse wheel to the pane under the pointer.
    pub(crate) fn hit(&self, x: u16, y: u16) -> Option<Pane> {
        let inside = |r: &Rect| {
            r.width > 0
                && r.height > 0
                && x >= r.x
                && x < r.x.saturating_add(r.width)
                && y >= r.y
                && y < r.y.saturating_add(r.height)
        };
        if inside(&self.sessions) {
            Some(Pane::Sessions)
        } else if inside(&self.detail) {
            Some(Pane::Detail)
        } else {
            None
        }
    }
}

impl App {
    pub(crate) fn new(registry_path: PathBuf, socket: String) -> Self {
        Self::build(registry_path, socket, true)
    }

    /// The `pmtui broker` host. It polls no remote host: a second process delivering cross-host
    /// replies beside a dashboard would type each one twice.
    pub(crate) fn headless(registry_path: PathBuf, socket: String) -> Self {
        let mut app = Self::build(registry_path, socket, false);
        app.brokers_without_ui = true;
        app
    }

    fn build(registry_path: PathBuf, socket: String, poll_remotes: bool) -> Self {
        let agent_tmux = Box::new(TmuxDriver::with_socket(&socket));
        // Derived ONCE, here, from the registry this dashboard owns: the log and the preferences
        // belong to the same directory as the state they describe, and a scratch registry therefore
        // gets a scratch log and scratch preferences.
        let status_log = status_log::log_path(&registry_path);
        let settings_path = crate::settings::settings_path(&registry_path);
        // An unparseable `pmtui.json` must not cost the human their dashboard, so the default
        // stands and the error is reported here (`main`'s theme report cannot see it: a broken
        // file yields no theme id to refuse). SAFE ONLY WHILE EVERY FIELD IS COSMETIC — a setting
        // that changes what pmtui DOES must make this a hard failure instead.
        let (settings, settings_error) = match crate::settings::load(&settings_path) {
            Ok(settings) => (settings, String::new()),
            // "could not" is load-bearing, not prose: `status_is_failure` keys on it, and a status
            // it does not match is drawn GREEN — the colour of success. The error itself names the
            // path and the position.
            Err(error) => (
                crate::settings::Settings::default(),
                format!("could not read your settings: {error:#}"),
            ),
        };
        let mut a = App {
            registry_path,
            socket,
            projects: Vec::new(),
            selected: 0,
            mode: UiMode::Normal,
            board_detail_open: false,
            return_to_board_after_create: false,
            return_to_board_after_send: false,
            update_status: crate::update::Status::Unchecked,
            update_installed: None,
            pending_check: false,
            pending_install: None,
            pending_relaunch: false,
            relaunch_exe: agent_manager::selfexec::current_exe(),
            repair_url: std::env::var("PMTUI_REPAIR_URL")
                .ok()
                .filter(|url| !url.is_empty()),
            installer_path: crate::app::updates::installer_from_env(),
            return_to_board_after_answer: false,
            return_to_board_after_switch: false,
            return_to_board_after_action: false,
            answering_stop_id: None,
            status: settings_error,
            status_seen: std::cell::RefCell::new((String::new(), std::time::Instant::now())),
            status_log,
            last_logged: None,
            settings_path,
            pending_remote_attach: None,
            pending_remote_update: None,
            remote: agent_manager::remote::RemoteFleet::spawn(if poll_remotes {
                settings.hosts.clone()
            } else {
                Vec::new()
            }),
            settings,
            themes: agent_manager::theme::available(),
            detail_scroll: 0,
            should_quit: false,
            dashboard_owner_nonce: None,
            brokers_without_ui: false,
            pending_brief_edit: None,
            pending_directive_edit: None,
            pending_send: None,
            initial_message_retries: std::collections::HashMap::new(),
            message_drafts: std::collections::HashMap::new(),
            sending_messages: Default::default(),
            sending_writes: Default::default(),
            send_submission: None,
            next_send_tag: 0,
            delivered_replies: std::collections::HashSet::new(),
            pending_chat: None,
            pending_create_chat: None,
            pending_attach_loop: None,
            pending_fork: None,
            pending_first_chat: None,
            armed_drains_left: None,
            scroll_max: std::cell::Cell::new(usize::MAX),
            answer_scroll_top: std::cell::Cell::new(0),
            daemon_live: std::cell::Cell::new(None),
            daemon_down_streak: std::cell::Cell::new(0),
            spawned_pmd: std::cell::RefCell::new(Vec::new()),
            agent_tmux,
            driver_for_socket: Box::new(tmux_driver_for_socket),
            spawn_write: Box::new(spawn_write_on_a_thread),
            detail_max: std::cell::Cell::new(0),
            panes: std::cell::Cell::new(PaneRects::default()),
            agent_pane_fit: std::cell::RefCell::new(None),
            idle_gate: std::collections::HashMap::new(),
            needy_notified: None,
            notifier: needy_notify::terminal_notifier(),
            claude_home: None,
            pmtui_bin: tmux::pmtui_bin_for_current_process(),
            decisions_seen: std::collections::HashMap::new(),
            remote_audit: None,
            far_dir_completion: None,
            select_when_listed: None,
            schedule: Default::default(),
            row_hits: std::cell::RefCell::new(Vec::new()),
            settings_hits: std::cell::RefCell::new(Vec::new()),
            create_hits: std::cell::RefCell::new(Vec::new()),
            key_hits: std::cell::RefCell::new(Vec::new()),
            top_hits: std::cell::RefCell::new(Vec::new()),
            preview_attach_hit: std::cell::Cell::new(Rect::ZERO),
            composer_hit: std::cell::Cell::new(Rect::ZERO),
            switch_hits: std::cell::RefCell::new(Vec::new()),
            board_hits: std::cell::RefCell::new(Vec::new()),
            board_column_hits: std::cell::RefCell::new(Vec::new()),
            board_column_start: std::cell::Cell::new(0),
            board_lane_offsets: std::cell::Cell::new([0; BoardColumn::ALL.len()]),
            preview_capture: std::cell::RefCell::new(None),
            model_catalog: std::collections::HashMap::new(),
            spawn: SpawnBroker::default(),
        };
        a.refresh();
        a
    }

    /// Who the terminal of session `id` belongs to, handed to the agent inside it on every
    /// launch this dashboard makes: its stable id, its per-session state directory under
    /// `root`, and this pmtui.
    pub(crate) fn managed_env(&self, id: &str, root: &Path) -> tmux::ManagedEnv {
        tmux::ManagedEnv {
            session_id: id.to_string(),
            state_dir: ProjectPaths::for_session(root, id).state_dir(),
            pmtui_bin: self.pmtui_bin.clone(),
            // THIS dashboard's list, not the default path: one pmtui owns one registry/socket pair,
            // and an agent that had to guess resolved peers in whichever fleet lives at the default.
            registry: Some(self.registry_path.clone()),
        }
    }

    /// Size the selected row's detached pane(s) to the preview's TEXT width, deduped against
    /// [`App::agent_pane_fit`] so a still dashboard forks nothing. Skipped for a preview too small
    /// to reflow an engine into. See docs/decisions.md, "The preview fits the agent's own terminal
    /// to the preview's TEXT width".
    pub(crate) fn fit_agent_pane(
        &self,
        id: &str,
        loop_s: &str,
        chat_s: &str,
        cols: u16,
        rows: u16,
    ) {
        if cols < 40 || rows < 8 {
            return;
        }
        let key = (id.to_string(), cols, rows);
        if self.agent_pane_fit.borrow().as_ref() == Some(&key) {
            return;
        }
        let _ = self.agent_tmux.resize_window(loop_s, cols, rows);
        if chat_s != loop_s {
            let _ = self.agent_tmux.resize_window(chat_s, cols, rows);
        }
        // Captures are geometry-dependent. A taller pane can expose older alternate-screen rows,
        // so the next read must not reuse bytes captured before this resize.
        *self.preview_capture.borrow_mut() = None;
        // NO `clear_history`. The preview scrolls through the pane's tmux SCROLLBACK (`capture-pane
        // -S`), and `clear-history` wipes exactly that, collapsing `detail_max` to ~0 — so clearing
        // on a fit left the row UNSCROLLABLE (user: *"i cannot scroll ... all the way to the top"* /
        // *"we can ignore the resize if it breaks scrolling"*). A resize PRESERVES scrollback
        // (verified against real tmux: `capture -S -600` is unchanged by `resize-window`, gutted only
        // by `clear-history`), so a reflow needs no repaint here. The cosmetic stale frame a resize
        // can stack ABOVE the transcript is the accepted trade for a preview that scrolls. Chunked
        // height growth means a steady dashboard reflows only on a real width/scroll-boundary
        // change, so those are rare anyway.
        *self.agent_pane_fit.borrow_mut() = Some(key);
    }

    /// Forget the last applied pane fit so the next render re-applies it. Called after any
    /// attach: tmux resized the pane to the human's real terminal on `Enter` (`window-size
    /// latest`), so without this the dedupe would think the pane is still at the preview size
    /// and leave it oversized — clipping the transcript — until the next real size change.
    pub(crate) fn forget_agent_pane_fit(&self) {
        *self.agent_pane_fit.borrow_mut() = None;
    }

    /// Open the Settings view on its first row, with every dropdown closed.
    pub(crate) fn open_settings(&mut self) {
        self.mode = UiMode::Settings {
            cursor: 0,
            open: None,
        };
    }

    /// Leave Settings for the session list, applying nothing.
    pub(crate) fn close_settings(&mut self) {
        self.mode = UiMode::Normal;
    }

    /// One setting, resolved for the frame (or the keypress) that needs it.
    ///
    /// Built on demand rather than cached: it is one row's worth of work, and a cached copy is how a
    /// settings page starts showing a value the process no longer has.
    pub(crate) fn setting_row(
        &self,
        kind: crate::settings::SettingKind,
    ) -> crate::settings::SettingRow {
        use crate::settings::{SettingKind, SettingOption, SettingRow};
        match kind {
            SettingKind::Theme => {
                let active = agent_manager::theme::active();
                let options: Vec<SettingOption> = self
                    .themes
                    .iter()
                    .map(|choice| SettingOption {
                        label: choice.display.clone(),
                        note: choice.variant.to_string(),
                        value: choice.id.clone(),
                    })
                    .collect();
                let current = options.iter().position(|option| option.value == active);
                SettingRow {
                    // The DISPLAY name, because that is what the dropdown offers; the id lives in the
                    // file, which the view names at its foot.
                    value: current.map_or_else(
                        || format!("{active} (unknown)"),
                        |i| options[i].label.clone(),
                    ),
                    current,
                    options,
                }
            }
            // THE COUNT IS THE VALUE, because "how many machines will this touch?" is the one
            // thing a human needs before pressing a key that runs an installer on other people's
            // boxes. No list: like `Updates`, it acts.
            SettingKind::Hosts => SettingRow {
                value: match self.remote.hosts().len() {
                    0 => "none".to_string(),
                    1 => format!("1 · {}", self.remote.hosts()[0].display()),
                    n => format!("{n} hosts"),
                },
                current: None,
                options: Vec::new(),
            },
            // TWO ROWS, AND THE SYSTEM ONE NAMES THE OFFSET IT FOUND, because "System" alone does
            // not tell a person whether this box is the UTC one. The value column shows the zone in
            // force, so the Scheduler tab's times can be read against it without leaving Settings.
            SettingKind::Timezone => {
                let system = agent_manager::clock::local_utc_offset_secs();
                let options = vec![
                    crate::settings::SettingOption {
                        label: format!("System ({})", crate::settings::fmt_utc_offset(system)),
                        note: "follows this machine's clock".into(),
                        value: String::new(),
                    },
                    crate::settings::SettingOption {
                        label: "UTC".into(),
                        note: "times mean UTC wherever this runs".into(),
                        value: "0".into(),
                    },
                ];
                // THERE IS ALWAYS ONE IN FORCE, unlike a theme that may name an id this build does
                // not ship: absence IS the system row, which is the default and what every
                // dashboard did before there was a setting.
                let at = usize::from(self.settings.tz_offset_secs == Some(0));
                SettingRow {
                    value: options[at].label.clone(),
                    current: Some(at),
                    options,
                }
            }
            SettingKind::RemoteUpdates => SettingRow {
                value: match self.remote.hosts().len() {
                    0 => "no hosts configured".to_string(),
                    1 => "1 host".to_string(),
                    n => format!("{n} hosts"),
                },
                current: None,
                options: Vec::new(),
            },
            SettingKind::Updates => SettingRow {
                value: self.update_status.value(self.update_installed.as_deref()),
                // NO LIST AT ALL. There is nothing in force to open on and nothing to choose
                // between, so `Enter` acts (`SettingKind::gesture`) and the third column says what
                // it will do — which is also what keeps this row one variant and no new key.
                current: None,
                options: Vec::new(),
            },
        }
    }

    /// The setting the cursor is on, while the Settings view is open.
    fn settings_kind(&self) -> Option<crate::settings::SettingKind> {
        let UiMode::Settings { cursor, .. } = &self.mode else {
            return None;
        };
        crate::settings::SettingKind::ALL.get(*cursor).copied()
    }

    /// The last index the LIVE cursor may take: the open dropdown's options, else the settings.
    fn settings_last_index(&self) -> usize {
        let open = matches!(self.mode, UiMode::Settings { open: Some(_), .. });
        match (open, self.settings_kind()) {
            (true, Some(kind)) => self.setting_row(kind).options.len().saturating_sub(1),
            _ => crate::settings::SettingKind::ALL.len().saturating_sub(1),
        }
    }

    /// Put the live Settings cursor — the open dropdown's, else the setting's — on `index`, clamped.
    /// The pointer's way in.
    pub(crate) fn settings_select(&mut self, index: usize) {
        let last = self.settings_last_index();
        let UiMode::Settings { cursor, open } = &mut self.mode else {
            return;
        };
        *open.as_mut().unwrap_or(cursor) = index.min(last);
    }

    /// Drop the selected setting's dropdown, starting on the value in force.
    ///
    /// Opening ON the current value is what makes the dropdown answer "what is set?" before it offers
    /// to change it, and it is why opening and closing one changes nothing.
    pub(crate) fn settings_open(&mut self) {
        let Some(kind) = self.settings_kind() else {
            return;
        };
        // AN ACTING ROW NEVER OPENS. One keypress does the thing, because a list holding a single
        // option asks a question with one answer.
        if kind.gesture() == crate::settings::Gesture::Act {
            self.act_on_setting(kind);
            return;
        }
        let start = self.setting_row(kind).current.unwrap_or(0);
        if let UiMode::Settings { open, .. } = &mut self.mode {
            *open = Some(start);
        }
    }

    /// `Enter` on a row whose gesture is Act: do the one thing its state says is next.
    fn act_on_setting(&mut self, kind: crate::settings::SettingKind) {
        match kind {
            // A picking row cannot reach here — `settings_open` routed on the gesture — but saying
            // so as a no-op beats an `unreachable!` that a future variant could reach for real.
            crate::settings::SettingKind::Theme | crate::settings::SettingKind::Timezone => {}
            crate::settings::SettingKind::RemoteUpdates => self.request_remote_updates(),
            crate::settings::SettingKind::Hosts => self.begin_hosts(),
            crate::settings::SettingKind::Updates => match crate::update::next(&self.update_status)
            {
                crate::update::Next::Check => self.request_check(),
                crate::update::Next::Install { .. } => self.request_update(),
                // A too-old installer cannot repair itself by being run, so this is the one action
                // that fetches a fresh script first.
                crate::update::Next::FixInstaller => self.request_repair(),
            },
        }
    }

    /// Close the dropdown, applying nothing. The cursor stays on its setting.
    pub(crate) fn settings_close(&mut self) {
        if let UiMode::Settings { open, .. } = &mut self.mode {
            *open = None;
        }
    }

    /// Move whichever Settings cursor is live by `delta`, clamped.
    ///
    /// Clamped rather than wrapped, and it applies NOTHING: the value changes when the human presses
    /// Enter, so walking a dropdown past thirty-eight themes never repaints the screen out from under
    /// them.
    pub(crate) fn settings_move(&mut self, delta: isize) {
        let last = self.settings_last_index();
        let UiMode::Settings { cursor, open } = &mut self.mode else {
            return;
        };
        let live = open.as_mut().unwrap_or(cursor);
        let next = (*live as isize)
            .saturating_add(delta)
            .clamp(0, last as isize);
        *live = next as usize;
    }

    /// Apply the option under the open dropdown's cursor, then close the dropdown.
    ///
    /// A no-op when no dropdown is open, which is what keeps `Enter` on a settings ROW from committing
    /// a value the human has not been shown.
    pub(crate) fn settings_commit(&mut self) {
        let (
            UiMode::Settings {
                open: Some(pick), ..
            },
            Some(kind),
        ) = (&self.mode, self.settings_kind())
        else {
            return;
        };
        let row = self.setting_row(kind);
        let Some(option) = row.options.get(*pick).cloned() else {
            return;
        };
        self.commit_setting(kind, &option);
        self.settings_close();
    }

    /// Put one setting's chosen value into force and remember it.
    ///
    /// Applies FIRST and saves second, and reports either failure: a value that cannot be applied must
    /// not be written to the preferences file, or the next start would fail the same way with nothing
    /// on screen saying why.
    pub(crate) fn commit_setting(
        &mut self,
        kind: crate::settings::SettingKind,
        option: &crate::settings::SettingOption,
    ) {
        use crate::settings::SettingKind;
        match kind {
            SettingKind::Theme => {
                if let Err(e) = agent_manager::theme::apply(&option.value) {
                    self.status = format!("could not use theme {}: {e:#}", option.value);
                    return;
                }
                self.settings.theme = option.value.clone();
            }
            // AN EMPTY VALUE IS THE SYSTEM ROW, not a missing one: `None` means "read the clock",
            // which is a real choice and the default, so it is stored by being absent.
            SettingKind::Timezone => {
                self.settings.tz_offset_secs = match option.value.as_str() {
                    "" => None,
                    other => other.parse().ok(),
                };
            }
            // AN ACTING ROW HAS NOTHING TO COMMIT. It carries no options, so no dropdown can open
            // over it and no option can reach here — and the save below must not run, because
            // writing an action into `pmtui.json` would make it a preference applied at every start.
            SettingKind::Updates | SettingKind::RemoteUpdates | SettingKind::Hosts => return,
        }
        let name = kind.name().to_lowercase();
        match crate::settings::save(&self.settings_path, &self.settings) {
            Ok(()) => self.status = format!("{name} → {}", option.label),
            // The value IS in force; only remembering it failed, and saying so is the difference
            // between "it did not work" and "it will not survive a restart".
            Err(e) => {
                self.status = format!(
                    "{name} → {} for now; could not save it ({e:#})",
                    option.label
                );
            }
        }
    }

    /// Append the current [`App::status`] to the log FILE, if it says something new.
    ///
    /// Called from ONE place per input path — the end of `handle_key`, and the run loop after a
    /// refresh — rather than from the ~50 sites that assign `status`. That means the log records what
    /// the human actually SAW: the status as it stood when the frame was drawn, not every intermediate
    /// value a handler passed through.
    ///
    /// De-duplicates against the line last written, so a status that simply persists across frames —
    /// or a refused key held down — is one line rather than one per frame. A status that genuinely
    /// recurs later still gets its own line, with its own timestamp.
    pub(crate) fn record_status(&mut self) {
        if self.status.is_empty() || self.last_logged.as_deref() == Some(self.status.as_str()) {
            return;
        }
        self.last_logged = Some(self.status.clone());
        status_log::append(&self.status_log, &self.status);
    }

    /// Append a line to the status log that is NOT the status on screen — for the handful of events
    /// worth a record even though nothing shows them (the spawn broker's notes).
    ///
    /// Takes `&self`: the log is a file now, so noting something changes no dashboard state. It does
    /// not touch `last_logged` either, because that tracks the STATUS line and these are asides.
    pub(crate) fn log_line(&self, line: &str) {
        status_log::append(&self.status_log, line);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyHit {
    pub(crate) area: Rect,
    pub(crate) code: KeyCode,
    pub(crate) modifiers: KeyModifiers,
}

impl KeyHit {
    pub(crate) fn contains(&self, x: u16, y: u16) -> bool {
        rect_contains(self.area, x, y)
    }
}

pub(crate) fn rect_contains(area: Rect, x: u16, y: u16) -> bool {
    area.width > 0
        && area.height > 0
        && x >= area.x
        && x < area.x.saturating_add(area.width)
        && y >= area.y
        && y < area.y.saturating_add(area.height)
}
