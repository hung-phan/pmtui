//! `JobScheduler` — drives ONE `Mode::AgentLoop` session as a persistent interactive
//! `claude`/`codex`. The agent is born once in the project's unified tmux terminal
//! ([`crate::tmux::session_name`]) and lives for the session's lifetime; the daemon is only
//! its metronome and observer, typing a nudge via [`Driver::send_keys`] when the cadence is
//! due AND the agent is idle-at-prompt AND no human is attached or chatting. There is
//! deliberately no machine `Done` — done is human-only.
//!
//! Two decoupled clocks: the daemon's 500ms liveness sweep drives [`JobScheduler::tick`] at
//! zero token cost, and the ledger's cadence ([`JobRun::Monitoring`]`{until}`) gates when the
//! next nudge is due.
//!
//! One file per concern: `session` is the agent's own lifecycle, `drive` is what one tick may
//! do to a live pane, `nudge` is when a heartbeat is due and what it types, `marker` is what
//! the agent's report may do to the ledger, `supervisor` + `fallback` are the consult and its
//! failures, `stops` is parking on a human and coming back, `budget` holds the bounded-runtime
//! budgets. This file keeps the struct, the tick router, and the ONE ledger writer.

use std::cell::Cell;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::advise;
use crate::clock::{Clock, Epoch};
use crate::job::{self, AgentLoopState, AutopilotEventKind, JobRun};
use crate::registry::Engine;
use crate::state::{self, Config, DriverState, ExitReason, ProjectPaths};
use crate::tmux::{self, Driver};

use self::fallback::AdviseHealth;
use self::supervisor::{AdviseInFlight, SUPERVISOR_ENV};

mod appointment;
mod budget;
mod dialog_advice;
mod drive;
mod fallback;
mod marker;
mod nudge;
mod progress;
mod session;
mod stops;
mod supervisor;

// Every item the rest of the crate reaches as `agent_manager::job_engine::<Item>` is
// re-exported here, so splitting the engine into submodules moved no public path:
// src/daemon/, src/bin/pmtui/ and tests/integration/ name these exactly as before.
pub use self::budget::{DEFAULT_MAX_WAKES, DEFAULT_MAX_WALL_CLOCK_S};
// The recheck/confirmation interval, re-exported for the VIEW: `agent_loop_next_action`
// floors the monitoring countdown at this value so the row never shows a `check in 0s`
// that `drive` will only re-park (user: *"when the timer countdown to 0s on autopilot, it
// doesn't send immediately. it resets to 5 or 10s"*). The const lives in `drive` because
// that is where the re-park happens; the view is the only out-of-engine consumer.
pub(crate) use self::drive::BUSY_RECHECK_S;
pub use self::marker::parse_report;
#[cfg(test)]
pub(crate) use self::nudge::loop_nudge_prompt;
pub use self::nudge::{
    CADENCE_MAX_S, CADENCE_MIN_S, DEFAULT_CADENCE_S, LoopNudgePromptInput, STALE_PLAN_NUDGE_STREAK,
    SinceLastWake, human_cadence, loop_nudge_prompt_for_engine,
};
pub use self::session::{claude_conversation_exists, mint_uuid_v4};
// The Milestone-C recent-history projection, re-exported so the decider-benchmark integration
// test (`tests/integration/decider_bench.rs`) can drive arm B through the REAL projection path
// rather than a hand-built approximation.
pub use self::supervisor::project_situation;

/// `raw.jsonl` size ceiling (~2 MB) before it rotates to a single `.1` generation
/// (~4 MB/session total). Machine full-fidelity, so the ceiling is generous.
const RAW_JSONL_MAX_BYTES: u64 = 2 * 1024 * 1024;
/// `decisions.md` size ceiling before it rotates to a single `.1` generation. The human
/// file is sparse (Escalated/Stalled only), so this is small — it exists so even the sparse
/// file cannot grow unbounded over a multi-day session.
const DECISIONS_MD_MAX_BYTES: u64 = 256 * 1024;

/// What one [`JobScheduler::tick`] did — the daemon routes escalations / stuck
/// notifications from this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobTick {
    /// No per-session ledger yet: creating it is pmtui's job at intake (S4); the
    /// engine never bootstraps a session. This is the idle/no-op tick.
    WaitingForIntake,
    /// Parked between nudges (or on cold-start grace / a busy-pane recheck / a
    /// human-attached defer); the next nudge is due at `until` (the cadence timer).
    Monitoring { until: Epoch },
    /// Parked on the human; carries the escalating open-stop ids.
    Escalated(Vec<String>),
    /// A bounded budget was hit (too many nudges / too long unattended) — surfaced
    /// once, then parked as a `Blocked` stuck stop. Carries the reason.
    Stuck(String),
}

/// Drives one `Mode::AgentLoop` session over its per-session ledger + `driver.json`.
pub struct JobScheduler {
    /// The registry id of the session (raw; used for tmux naming + diagnostics).
    project_id: String,
    /// The REAL project root = the worker's cwd (shared across sessions in a folder).
    work_dir: PathBuf,
    /// The per-session state subtree (`.project-state/sessions/<id>/`).
    paths: ProjectPaths,
    /// The engine (`claude`/`codex`) the persistent session runs.
    engine: Engine,
    /// The per-session worker model passed to the engine as `--model`/`-m` at launch
    /// (`ProjectEntry.worker_model`, read from the pmtui-owned registry). `None` ⇒ no flag,
    /// so the engine uses its own default.
    worker_model: Option<String>,
    /// In-memory run state (the drive guard + crash-recovery mirror); kept in
    /// lock-step with the ledger's `run` field.
    run: JobRun,
    /// Bounded-runtime budget: nudges since the session was last touched by a human
    /// (a `Blocked` answer resets it). At `max_wakes` the loop escalates instead of
    /// nudging forever. In-memory (a daemon restart starts a fresh window, like the
    /// notify-dedup set); `0` disables the budget.
    wakes: u64,
    max_wakes: u64,
    /// Bounded wall-clock budget (seconds; `0` disables). Escalates — never
    /// terminates — once `now - window_start >= max_wall_clock_s`.
    max_wall_clock_s: u64,
    /// When the current wall-clock window opened — the first tick that DROVE the live
    /// session after a reset ([`JobScheduler::budget_backstop`]) — or `None` before any
    /// such tick / after a human answer. Deliberately NOT "the first successful nudge":
    /// tying it to a send made the budget vacuous for a session that never nudges (an agent
    /// that keeps self-scheduling `monitoring` naps ran unbounded). In-memory, like
    /// `wakes`: a daemon restart starts a fresh window (consistent with the notify-dedup
    /// set), which is fail-safe — it can only ever DELAY an escalation.
    window_start: Option<Epoch>,
    /// WHEN THE HUMAN ARRIVED, in memory: the open end of an attach, banked into the LEDGER's
    /// `human_held_for` when they leave. Only the duration needs to survive a restart, and the
    /// ledger is where it lives — see `AgentLoopState::human_held_for` for why both halves exist.
    human_present_since: Option<Epoch>,
    /// Stall backstop window: when the pane was FIRST seen continuously Busy with no
    /// intervening progress, else `None`. RESET on every sign of life — an idle nudge, a valid
    /// marker bump, a human attaching, a cold-start launch, an answer-resume. In-memory, so a
    /// restart just restarts the timer, which can only ever DELAY an escalation.
    busy_since: Option<Epoch>,
    /// Normalized transcript fingerprint from the last positively captured Busy pane. A change is
    /// observable progress and rebases `busy_since`; volatile spinner/footer counters are excluded.
    /// In-memory only, so a daemon restart conservatively starts a fresh inactivity window.
    last_busy_progress_fingerprint: Option<u64>,
    /// Consecutive `PaneActivity::Idle` observations since the last nudge / Busy observation /
    /// human touch; [`JobScheduler::reset_idle_gate`] lists every invalidating event. In-memory,
    /// so a lost value costs one extra [`BUSY_RECHECK_S`] and never types a nudge early.
    idle_confirmations: u32,
    /// The transcript fingerprint ([`tmux::idle_fingerprint`]) of the last counted Idle
    /// observation, or `None` when the gate is unarmed. The gate advances only on a MATCH, so a
    /// streaming pane (whose transcript grows) re-arms instead of being nudged.
    last_idle_fingerprint: Option<u64>,
    /// The turn-complete count (bytes in `paths.turn_signal()`, one per turn appended by the
    /// engine's turn-end hook) observed at the LAST delivered nudge. A count that has not
    /// advanced means "the agent has not finished the turn I nudged"; one that HAS advanced is
    /// not trusted as "idle now" and defers to the fingerprint gate. Set on a delivered nudge
    /// and cleared ONLY at cold-start relaunch — NOT in `reset_idle_gate`, because it must
    /// survive the `busy_recheck` that fires on every in-progress recheck.
    turns_at_nudge: Option<u64>,
    /// The pmtui-owned registry seed (`registry.conversation_id`): the id of the
    /// conversation the human's first interactive chat created. Consulted by
    /// `ensure_session` ONLY when the ledger's `conversation_id` is `None` on the
    /// first launch — the daemon then ADOPTS (resumes) it instead of minting a fresh
    /// one, so the persistent session picks up the conversation the human started.
    /// Refreshed each sweep by [`JobScheduler::set_registry_seed`] (pmtui writes the
    /// seed AFTER the runner was built).
    registry_seed: Option<String>,
    /// Exact file revision last observed for `needs-you.json` (mtime, length, inode). This is the
    /// cheap process-local pre-check; durable replay protection is the ledger's semantic marker
    /// fingerprint. Reading metadata and bytes from one opened file prevents an atomic replacement
    /// from mixing one revision's metadata with another revision's content.
    last_marker_stamp: Option<marker::MarkerStamp>,
    /// Whether the supervisor may be consulted at all (m20, Rule 8). Read ONCE from
    /// `PM_SUPERVISOR` when the scheduler is built, and default ON — see
    /// [`advise::supervisor_enabled`] for the argument. Held as a field rather than
    /// re-read per tick so it can be driven directly by
    /// [`JobScheduler::set_supervisor_enabled`]: mutating process env is `unsafe` in
    /// edition 2024 and unsound under parallel tests, and pmd's env is fixed at launch
    /// anyway, so a field loses nothing.
    advise_enabled: bool,
    /// The supervisor consult spawned and not yet reaped, or `None` (m20). At most ONE
    /// per session at a time: a consult is only started from the auto-flow branch, and
    /// that branch cannot run again until this one resolves (the tick it starts parks a
    /// short recheck and never nudges).
    ///
    /// `Box`ed because a `JobScheduler` is one variant of `daemon::Driven`, and inlining
    /// ~200 bytes that are `None` on virtually every tick made that enum lopsided enough
    /// to trip `clippy::large_enum_variant`. A consult is rare, so one allocation when it
    /// starts is free; keeping the sweep's per-session state small is not.
    advise: Option<Box<AdviseInFlight>>,
    /// A consult that was in flight when the PREVIOUS daemon process died, recovered from
    /// the ledger by [`JobScheduler::restore_from_disk`] (m23 bug 1).
    ///
    /// Deliberately NOT rebuilt as an `advise` — its nonce and option list are gone, so
    /// nothing could validate a reply against them, and re-adopting the reply would mean
    /// trusting bytes the harness can no longer prove are an answer to the question it
    /// asked. All the restarted daemon can honestly do is surface the original audited
    /// question to the human. Consumed once by
    /// [`JobScheduler::advise_step`]; dropped by [`JobScheduler::abandon_advice`] when the
    /// question stops being live.
    advise_orphaned: Option<job::ParkedAdvice>,
    /// Process-local decision-audit sequence. Deterministic preflight skips consume a number
    /// without spawning anything; actual consults also use the number in their `pmsup-` session
    /// and done-signal/log paths, so a stale consult's exit code cannot be read as a fresh one's.
    /// Resumed from the bounded completed audit and `advice_inflight` after restart. Numbers older
    /// than retained history may eventually repeat, which is harmless because no matching files
    /// survive that long.
    advise_seq: u64,
    /// Highest completed decider sequence whose transient files this process has already cleaned.
    ///
    /// The durable audit remains in the ledger; this cursor only prevents every ordinary ledger
    /// save from repeating filesystem probes for the same bounded history.
    advice_cleanup_seq: Cell<u64>,
    /// Whether the `claude` binary the supervisor needs is on `PATH`, probed lazily ONCE
    /// per session (`None` = not probed yet).
    ///
    /// A missing binary does NOT make [`Driver::spawn_step`] fail: the spawn succeeds and
    /// the shell exits 127, which reaches the harness as an ordinary "no result" — so on a
    /// codex-only box every session paid three `Capability` escalations before the latch
    /// noticed. Probing first turns that into one quiet latch and an immediate escalation.
    pub(super) advise_binary: Option<bool>,
    /// A PINNED answer about the decider binary, which the fresh probe check honours too.
    ///
    /// `advise_binary` alone is a CACHE, and a probe deliberately bypasses it to see a repaired
    /// install — so seeding the cache cannot make a probe test pass, and `binary_on_path` is a free
    /// function walking the real `PATH`. That made three probe tests pass only on a machine with the
    /// decider installed, and fail in CI, which has none. `PATH` interposition is refused here
    /// because `env::set_var` is process-global and this suite runs in parallel, so the override is
    /// explicit state instead. Only [`JobScheduler::set_decider_binary_available`] sets it; nothing
    /// in production does. → `docs/decisions.md`, "a test that needs the decider installed is not
    /// pinned".
    pub(super) advise_binary_pinned: Option<bool>,
    /// The supervisor's latch + streaks (see [`AdviseHealth`]).
    advise_health: AdviseHealth,
    /// `(pane fingerprint, advice text)` of the last verdict actually delivered — the
    /// anti-ping-pong memory (Rule 7). If a consult proposes byte-identical advice about
    /// a byte-identical pane, the worker did not act on what we already typed, so typing
    /// it again would loop; the harness refuses and escalates instead. In-memory, like
    /// every other counter here: losing it after a restart only costs one extra delivery.
    advise_last: Option<(u64, String)>,
    /// Whether THIS session's engine finds the `pmtui-worker` skill ([`crate::skills::installed`]).
    /// Checked every sweep; read by the nudge to pick the lean skill branch over
    /// the compact inline fallback.
    worker_skill_installed: bool,
    /// The home folder the worker-skill check reads; `None` reads `$HOME` and `$CLAUDE_CONFIG_DIR`. Tests set it via
    /// [`JobScheduler::set_skills_home`] so the real home never decides a result.
    skills_home: Option<PathBuf>,
    /// Override for claude's config dir (the `.claude` directory) used ONLY by the
    /// registry-seed existence probe ([`JobScheduler::seed_conversation_exists`]). `None`
    /// in production (resolved from `CLAUDE_CONFIG_DIR` / `$HOME/.claude` at probe time);
    /// tests point it at an isolated temp dir so the probe never reads the real store. Set
    /// via [`JobScheduler::set_claude_home`].
    claude_home: Option<PathBuf>,
    /// The canonical `pmtui` executable handed to the persistent terminal as `PMTUI_BIN`, or
    /// `None` to omit it. Set once by pmd ([`JobScheduler::set_pmtui_bin`]) from
    /// [`tmux::pmtui_bin_for_current_process`]: the scheduler has no pmtui path of its own.
    pmtui_bin: Option<PathBuf>,
    /// The session list this session's terminal names as `PMTUI_REGISTRY`; see
    /// [`JobScheduler::set_registry_path`]. `None` omits the variable.
    registry_path: Option<PathBuf>,
    /// Seconds east of UTC the schedule is read in. A field so a test can pin it.
    utc_offset_secs: i64,
    /// NO-PROGRESS circuit breaker (slice 1): escalate once the working tree is byte-identical
    /// across this many CONSECUTIVE nudges (`0` = disabled). Read ONCE from `PM_NO_PROGRESS`
    /// when the scheduler is built (default [`progress::DEFAULT_NO_PROGRESS_NUDGES`]); tests set
    /// it directly, like `max_wakes`.
    no_progress_threshold: u32,
    /// The [`progress::tree_fingerprint`] observed at the LAST nudge, or `None` when the run is
    /// unarmed / the tree is not observable. Compared against a fresh fingerprint on the next
    /// nudge to tell "the agent produced something" from "it is spinning". In-memory only,
    /// mirroring `busy_since`/`last_idle_fingerprint`: a lost value after a daemon restart just
    /// re-baselines (fail-safe — it can only ever DELAY an escalation, never fire one early).
    last_progress_fp: Option<u64>,
    /// How many consecutive nudges have produced NO change to the working tree. Advanced by
    /// [`JobScheduler::no_progress_backstop`], reset on a tree change (by the pure evaluator) or
    /// a human touch ([`JobScheduler::reset_no_progress`]). In-memory only (fail-safe like
    /// `last_progress_fp`).
    no_progress_streak: u32,
}

impl JobScheduler {
    /// Build a scheduler for one session. `project_id` names the session (tmux +
    /// logs); `work_dir` is the real project root (the worker's cwd); `session_id`
    /// selects the per-session state subtree via [`ProjectPaths::for_session`].
    pub fn new(
        project_id: impl Into<String>,
        work_dir: impl Into<PathBuf>,
        session_id: &str,
        engine: Engine,
        worker_model: Option<String>,
    ) -> Self {
        let work_dir = work_dir.into();
        let paths = ProjectPaths::for_session(&work_dir, session_id);
        let mut s = Self {
            project_id: project_id.into(),
            work_dir,
            paths,
            engine,
            worker_model,
            run: JobRun::Idle,
            wakes: 0,
            max_wakes: DEFAULT_MAX_WAKES,
            max_wall_clock_s: DEFAULT_MAX_WALL_CLOCK_S,
            window_start: None,
            human_present_since: None,
            busy_since: None,
            last_busy_progress_fingerprint: None,
            idle_confirmations: 0,
            last_idle_fingerprint: None,
            turns_at_nudge: None,
            registry_seed: None,
            last_marker_stamp: None,
            advise_enabled: advise::supervisor_enabled(
                std::env::var(SUPERVISOR_ENV).ok().as_deref(),
            ),
            advise: None,
            advise_orphaned: None,
            advise_seq: 0,
            advice_cleanup_seq: Cell::new(0),
            advise_binary: None,
            advise_binary_pinned: None,
            advise_health: AdviseHealth::default(),
            advise_last: None,
            worker_skill_installed: false,
            skills_home: None,
            claude_home: None,
            pmtui_bin: None,
            registry_path: None,
            utc_offset_secs: crate::clock::local_utc_offset_secs(),
            no_progress_threshold: progress::no_progress_threshold_from_env(
                std::env::var(progress::NO_PROGRESS_ENV).ok().as_deref(),
            ),
            last_progress_fp: None,
            no_progress_streak: 0,
        };
        s.restore_from_disk();
        s
    }

    /// Turn the LLM supervisor on or off for this session, overriding `PM_SUPERVISOR`. A field
    /// rather than the env var because `std::env::set_var` is `unsafe` in edition 2024 and
    /// process-global, so a test that flipped it would race every other test in the binary.
    pub fn set_supervisor_enabled(&mut self, enabled: bool) {
        self.advise_enabled = enabled;
    }

    /// Override the cached decider-binary availability result.
    ///
    /// Custom drivers and deterministic harnesses may deliberately execute children with a
    /// different `PATH` from the scheduler process (for example, a tmux wrapper that injects a
    /// stub CLI). Production leaves this unset and uses the one-shot process `PATH` probe.
    pub fn set_decider_binary_available(&mut self, available: bool) {
        self.advise_binary = Some(available);
        // PINNED, so a probe's fresh re-check honours it rather than walking the real PATH.
        self.advise_binary_pinned = Some(available);
    }

    /// Whether THIS session's engine finds the worker skill, so the nudge may take its lean
    /// branch. A missing skill takes the compact inline fallback, which keeps the floor.
    pub(crate) fn worker_skill_available(&self) -> bool {
        self.worker_skill_installed
    }

    /// Test hook (mirrors [`JobScheduler::set_supervisor_enabled`]): force the flag so a
    /// `FakeDriver` scenario can exercise either nudge branch deterministically.
    pub fn set_worker_skill_available(&mut self, v: bool) {
        self.worker_skill_installed = v;
    }

    /// Point the worker-skill check at `home` instead of `$HOME` and `$CLAUDE_CONFIG_DIR` (test/isolation hook).
    pub fn set_skills_home(&mut self, home: impl Into<PathBuf>) {
        self.skills_home = Some(home.into());
    }

    /// Point the registry-seed existence probe at a specific claude config dir (the
    /// `.claude` directory) instead of the real `CLAUDE_CONFIG_DIR` / `$HOME/.claude`.
    /// Test/isolation hook only: a real deployment leaves this `None`. Used so a
    /// `FakeDriver`/real-tmux scenario can decide the probe's answer (present the
    /// transcript ⇒ RESUME; a `projects` dir with no transcript ⇒ CREATE; no `projects`
    /// dir ⇒ the optimistic-resume fallback) without touching the machine's real store.
    pub fn set_claude_home(&mut self, home: impl Into<PathBuf>) {
        self.claude_home = Some(home.into());
    }

    /// Set the `pmtui` executable every launch of this session's terminal names as
    /// `PMTUI_BIN` (`None` omits the variable). pmd calls this once per runner with the
    /// `pmtui` beside its own executable.
    pub fn set_pmtui_bin(&mut self, bin: Option<PathBuf>) {
        self.pmtui_bin = bin;
    }

    /// Set the session list every launch of this session's terminal names as `PMTUI_REGISTRY`
    /// (`None` omits the variable). Set once per runner by pmd, from its own `--registry`.
    ///
    /// pmd NEEDS THIS TOO, not only the dashboard: pmd relaunches a session's terminal on its wake
    /// path, so without it the same session would carry the variable or not depending on which
    /// process last started it.
    pub fn set_registry_path(&mut self, registry: Option<PathBuf>) {
        self.registry_path = registry;
    }

    /// Who this session's terminal belongs to, for the agent inside it: the stable id, the
    /// per-session state directory, and pmtui when pmd found one.
    pub(crate) fn managed_env(&self) -> tmux::ManagedEnv {
        tmux::ManagedEnv {
            session_id: self.project_id.clone(),
            state_dir: self.paths.state_dir(),
            pmtui_bin: self.pmtui_bin.clone(),
            registry: self.registry_path.clone(),
        }
    }

    /// Store the latest registry seed (pmtui's first-spawn `registry.conversation_id`).
    /// Called each sweep BEFORE the tick so a seed pmtui writes AFTER the runner was
    /// built still reaches the live scheduler. It only records the seed — it never
    /// touches the de-poison latch (`seed_discarded`) or the verify latch
    /// (`adopted_unverified`), so a discarded seed stays discarded across sweeps.
    pub fn set_registry_seed(&mut self, seed: Option<&str>) {
        self.registry_seed = seed.map(|s| s.to_string());
    }

    /// Rebuild run state from disk after a restart (crash recovery). The seq counter
    /// and failure count resume from the last `driver.json` record so a restart
    /// never reuses a done-signal / tmux name and preserves backoff. An in-flight
    /// worker (`driver.json` still `Running`) is reconstructed as `Running` so the
    /// next tick *observes* it (no double-spawn); otherwise the ledger's persisted
    /// `run` (`Monitoring`/`Blocked`/`Idle`) is restored verbatim — a `Blocked` park
    /// resumes without re-notifying (the daemon's dedup starts fresh for one tick).
    fn restore_from_disk(&mut self) {
        let driver = state::read_json_opt::<DriverState>(&self.paths.driver())
            .ok()
            .flatten();
        let ledger = job::load(&self.paths).ok().flatten();

        // Crash recovery. A `Running` handle in `driver.json` means an EPHEMERAL `pmj-<seq>`
        // worker was in flight when the last daemon died: it is preserved AS `Running` so the
        // first tick's `Running` arm terminates that stray worker and re-drives, relaunching
        // the persistent session on the SAME `conversation_id`.
        //
        // THE PANE CHECK IS LOAD-BEARING. `ensure_session` records the PERSISTENT session's
        // own handle the same way and never marks it ended while it lives, so without this a
        // healthy live session was restored as `Running` and the next tick TERMINATED it — the
        // harness reaping the very agent it exists to keep alive, on every pmd restart, losing
        // the live REPL's in-flight turn. Only a `pmj-…` pane routes to terminate-and-re-drive;
        // the persistent one falls through to the ledger restore below.
        if let Some(d) = &driver
            && d.exit_reason == ExitReason::Running
            && d.pane != self.loop_session()
        {
            self.run = JobRun::Running {
                seq: d.step_id,
                session: d.pane.clone(),
                deadline: d.deadline,
            };
            return;
        }
        if let Some(l) = &ledger {
            self.run = l.run.clone();
            // THE LATCH IS DELIBERATELY PERSISTED, and `the_latch_never_falls_back_to_blanket_approval`
            // is what says so: a restarted daemon that forgot it would consult again and could
            // auto-approve on a transport that had already proved unusable. Escalating is the safe
            // side. I tried dropping it — on the argument that `AdviseHealth::warned` is in-memory,
            // so the loud half of the latch is already per-run — and that test refused it, correctly.
            //
            // The cost is real and is NOT fixed here: nothing clears the flag. `note_success` is the
            // only reset and a latched decider starts no consult (`supervisor.rs`), so there is no
            // path back. Measured on this machine: `start-up` carried `decider_latched: true` with
            // every later decision escalating unreviewed and no way to undo it. `pmd doctor` now at
            // least REPORTS it. A reset verb is a product decision, recorded in
            // `docs/review-backlog.md`.
            // → `docs/decisions.md`, "three right refusals are not a broken decider".
            self.advise_health.latched = l.decider_latched;
            // A LEGACY LATCH ARRIVES WITH `None` and is backfilled on the first tick that knows the
            // time — see `AdviseHealth::adopt_legacy_latch`. It cannot be done here: this runs with
            // no clock, and inventing one would be the fake-time mixing that bit the marker tests.
            self.advise_health.latched_at = l.decider_latched_at;
            self.advise_health.reason = l.decider_latch_reason.clone();
            self.advise_seq = self
                .advise_seq
                .max(l.decider_runs.iter().map(|run| run.seq).max().unwrap_or(0));
            // A supervisor consult the dead daemon spawned and never honoured. The reply is
            // unrecoverable (see `advise_orphaned`), but the DEBT is: resume the consult
            // counter so a fresh consult cannot inherit this one's done-signal path, and
            // hand the record to `advise_step`, which escalates the original audit.
            if let Some(parked) = l.advice_inflight.clone() {
                self.advise_seq = self.advise_seq.max(parked.seq);
                // Marker debt is escalated with its original audit. Dialog debt first terminates
                // the old consult and clears its audit, then the live screen is re-detected and
                // re-consulted without ever converting the choice into prose.
                self.advise_orphaned = Some(parked);
            }
        }
    }

    /// Advance the session by at most one tick. Never blocks: launching is detached
    /// and a nudge is a non-blocking `send-keys`.
    pub fn tick(&mut self, driver: &dyn Driver, clock: &dyn Clock) -> Result<JobTick> {
        let now = clock.now();
        // A MISSING per-session config is pmtui intake not yet finished (a create-time race),
        // not corrupt state: return the benign idle tick so the daemon's poison counter never
        // strikes a brand-new session. A config that EXISTS but is malformed still errors —
        // pmtui writes it atomically, so a present config is complete and a parse error is real
        // corruption. An existence probe that itself errors also fails SAFE toward idle.
        if !self.paths.config().try_exists().unwrap_or(false) {
            return Ok(JobTick::WaitingForIntake);
        }
        let config: Config = state::read_json(&self.paths.config())
            .with_context(|| format!("read config for {}", self.project_id))?;
        // pmd creates the ledger on the first driven tick. Human-owned cadence and
        // wake requests arrive through control.json and are folded into that ledger.
        let loaded = job::load(&self.paths)
            .with_context(|| format!("load agent-loop ledger for {}", self.project_id))?;
        let was_missing = loaded.is_none();
        let mut ledger = loaded.unwrap_or_else(|| AgentLoopState::fresh(self.engine, None, now));
        let mut control_changed_by_credit = false;
        // A HUMAN HAS LEFT: bank what they held onto the ledger BEFORE anything takes a copy of
        // it. The defer gates stamp `human_present_since` while a client is attached; the credit
        // is what keeps `report_debt_backstop` from reading their time as the agent's silence.
        //
        // HERE, AND NOT IN THE GATE THAT OBSERVES THE DETACH: a tick writes the ledger from its
        // own `base` copy several times, so a mid-tick write of this field was simply lost — my
        // first version banked it in `drive` and no credit ever reached disk. Before `base` is
        // taken, every later save carries it.
        if !self.human_present(driver, now)
            && let Some(since) = self.human_present_since.take()
            && now > since
        {
            ledger.human_held_for += now - since;
            ledger.credited_nudge = ledger.nudged_at;
            control_changed_by_credit = true;
        }
        let control = state::read_control(&self.paths)
            .with_context(|| format!("read control for {}", self.project_id))?;
        let mut control_changed = was_missing || control_changed_by_credit;
        let mut human_cadence_changed = false;
        // CLAMPED LIKE EVERY OTHER CONSUMER OF A CADENCE. `control.json` is hand-editable, and
        // `retime` PINS what it is given, so an out-of-range value became permanent: at one second
        // the loop nudges in a storm no agent can correct, because a pinned cadence outranks the
        // agent's own proposal. `nudge::retime`'s own path clamps; this was the one that did not.
        // Re-reading the same out-of-range value is then a no-op, so this does not churn.
        if let Some(secs) = control
            .human_cadence_s
            .map(|secs| secs.clamp(CADENCE_MIN_S, CADENCE_MAX_S))
            && (ledger.cadence_s != Some(secs) || !ledger.cadence_pinned)
        {
            ledger.retime(secs, now);
            control_changed = true;
            human_cadence_changed = true;
        }
        if control.wake_generation > ledger.applied_wake_generation {
            ledger.applied_wake_generation = control.wake_generation;
            ledger.nudged_at_seq = None;
            ledger.nudged_at_report_generation = None;
            if matches!(ledger.run, JobRun::Monitoring { .. }) {
                ledger.run = JobRun::Monitoring { until: now };
            }
            ledger.updated_at = now;
            control_changed = true;
        }
        // Codex reports its own conversation id through the turn hook, so reconcile on EVERY
        // tick: reading that file only at relaunch left the ledger empty for a live session's
        // whole life, and a worker-authored claim could land first and win permanently.
        if self.engine == Engine::Codex
            && let Some(id) = state::codex_identity::read(&self.paths)
            && ledger.conversation_id.as_deref() != Some(id.as_str())
        {
            ledger.conversation_id = Some(id);
            ledger.updated_at = now;
            control_changed = true;
        }
        if control_changed {
            self.save_control_ledger(&mut ledger, human_cadence_changed)?;
            self.run = ledger.run.clone();
        }

        // Before the router: a parked or not-yet-due row never reaches `drive`, and its
        // appointment must still be kept. Every arm below saves from this stamped `ledger`.
        self.keep_appointment(&config, &mut ledger, now)?;

        match self.run.clone() {
            // Idle / a due Monitoring → the DRIVE path (launch-once + nudge-if-idle).
            JobRun::Idle => self.drive(driver, now, &ledger, &config),
            JobRun::Monitoring { until } => {
                if now >= until {
                    self.drive(driver, now, &ledger, &config)
                } else if self.marker_revision_advanced() {
                    // OQ1 mtime-fast-path: a mid-cadence marker bump (e.g. the agent
                    // just wrote `blocked`) should park/escalate within ONE sweep, not
                    // after the full cadence. Gated by a single `metadata()` stat — when
                    // nothing changed this arm stays O(1) and returns the parked timer
                    // unchanged, so the no-marker path is byte-identical to today. This
                    // path is DISPOSER-ONLY: it never nudges and never shrinks the
                    // cadence (the daemon sweeps every 500ms, so falling into the full
                    // nudge path here would collapse the cadence — regression I1).
                    self.drive_marker_only(driver, now, &ledger, &config, until)
                } else {
                    Ok(JobTick::Monitoring { until })
                }
            }
            // Back-compat: a persistent session NEVER sets `Running`. A `Running` here
            // is an old ephemeral handle (an upgraded ledger). Terminate the stray
            // `pmj-<seq>` worker so it can't keep editing, then re-drive as if a due
            // Monitoring — which re-launches the persistent session resuming the SAME
            // conversation id.
            JobRun::Running { session, .. } => {
                let _ = driver.terminate(&session);
                self.run = JobRun::Monitoring { until: now };
                self.drive(driver, now, &ledger, &config)
            }
            JobRun::Blocked { stop_ids, since } => {
                self.on_blocked(driver, now, &ledger, &stop_ids, since)
            }
        }
    }

    /// The tmux session name for this session's ONE persistent interactive agent.
    fn loop_session(&self) -> String {
        tmux::session_name(&self.project_id, &self.work_dir)
    }

    /// The ONE ledger writer in this engine. Every `job::save` goes through here.
    ///
    /// Its whole job is to stamp `advice_inflight` from the in-memory truth on EVERY write,
    /// which makes the consult's durability structural rather than a list of places somebody
    /// has to remember. The alternative — a durable placeholder each exit must consciously
    /// clear — is a trap: a consult has FIVE exits, three of them funnelling through
    /// `park_capability_stop`, and `on_blocked` then APPENDS the human's answer to whatever is
    /// parked in `pending_context`, so one missed exit delivers a human's refusal with a
    /// blanket auto-approval stapled in front of it.
    ///
    /// The only caller obligation: whoever STARTS a consult sets `self.advise` before saving.
    fn save_ledger(&self, next: &mut AgentLoopState) -> Result<()> {
        self.save_ledger_inner(next, true)
    }

    /// [`Self::save_ledger`] for a test that needs to move a persisted field the engine owns —
    /// re-opening a report debt by stamping a new `nudged_at`, for instance, which no fixture
    /// helper can do because pmd is the only writer.
    #[cfg(test)]
    pub(crate) fn save_ledger_for_test(&self, next: &mut AgentLoopState) {
        self.save_ledger(next).expect("save the test ledger");
    }

    /// Save state after folding in `control.json`.
    ///
    /// A newly read human cadence is authoritative over the older pinned value on disk. Re-merging
    /// that old value would undo the edit and make every sweep restart the deadline from `now`.
    /// Wake-only control changes still use the ordinary pinned-cadence race protection.
    fn save_control_ledger(
        &self,
        next: &mut AgentLoopState,
        human_cadence_changed: bool,
    ) -> Result<()> {
        self.save_ledger_inner(next, !human_cadence_changed)
    }

    fn save_ledger_inner(
        &self,
        next: &mut AgentLoopState,
        preserve_pinned_cadence: bool,
    ) -> Result<()> {
        next.advice_inflight = self.parked_advice();
        next.decider_latched = self.advise_health.latched;
        next.decider_latched_at = self.advise_health.latched_at;
        next.decider_latch_reason = self.advise_health.reason.clone();
        // PRESERVE A HUMAN-PINNED CADENCE across this write. pmtui's `c` edit sets `cadence_s`
        // and `cadence_pinned` on disk out of band, while `next` was cloned from the `base`
        // loaded at the START of this tick, so a human edit landing mid-tick would be reverted
        // by a stale clone. Safe because `adopt_cadence` bails on a pinned ledger; an UNPINNED
        // on-disk copy is left untouched, where pmd's own value is the authority.
        if preserve_pinned_cadence
            && let Ok(disk) = state::read_json::<AgentLoopState>(&self.paths.pmstate())
            && disk.cadence_pinned
        {
            next.cadence_s = disk.cadence_s;
            next.cadence_pinned = true;
        }
        job::save(&self.paths, next)?;
        self.cleanup_completed_advice_artifacts(next);
        Ok(())
    }

    /// The consult debt this session currently owes: the live in-flight consult, or one
    /// inherited from a dead daemon and not yet honoured. `None` = nothing owed.
    fn parked_advice(&self) -> Option<job::ParkedAdvice> {
        self.advise
            .as_ref()
            .map(|i| i.parked.clone())
            .or_else(|| self.advise_orphaned.clone())
    }

    /// Reset the idle-confirmation gate: BOTH the consecutive-Idle counter and the
    /// transcript fingerprint it compares across observations. Called wherever earlier Idle
    /// observations of the pane are invalidated — a Busy observation, a human touch, a
    /// cold-start launch, a delivered nudge, a dead pane, an answer-resume — so the next
    /// nudge must re-earn two consecutive, byte-STABLE Idle captures rather than inheriting
    /// a stale count OR a stale fingerprint (a fingerprint outliving its count could let a
    /// single post-reset Idle that happens to match confirm on its own).
    fn reset_idle_gate(&mut self) {
        self.idle_confirmations = 0;
        self.last_idle_fingerprint = None;
        // NB: `turns_at_nudge` is deliberately NOT cleared here. `busy_recheck` calls this on
        // EVERY in-progress recheck, and the turn-count baseline must SURVIVE those (it is
        // exactly the "still awaiting the turn I nudged" state). It is set on a delivered
        // nudge and cleared only at cold-start relaunch (`ensure_session`), where a persisted
        // signal file would otherwise be compared against a stale baseline.
    }

    /// The number of turns the launched engine has completed so far = the SIZE of the
    /// per-session turn-complete signal (one byte appended per turn by the engine's turn-end
    /// hook), or `0` when the file is absent (the hook never fired). Read-only stat.
    fn turn_count(&self) -> u64 {
        std::fs::metadata(self.paths.turn_signal())
            .map(|m| m.len())
            .unwrap_or(0)
    }

    /// Persist `run` (+ `updated_at`) onto the ledger and mirror it in memory — the
    /// small "re-park" save used for a busy-pane recheck or a transient-error recheck.
    ///
    /// `event` records ONE autopilot decision onto the ledger's [`AgentLoopState::events`]
    /// feed as part of the same write (coalesced, so a held nudge rechecked every few
    /// seconds is one "held ×N" line). `None` for a re-park that is not itself a
    /// human-facing decision (a supervisor poll, the marker-only fast-path).
    fn persist_run(
        &mut self,
        base: &AgentLoopState,
        now: Epoch,
        run: JobRun,
        event: Option<AutopilotEventKind>,
    ) -> Result<()> {
        let mut next = base.clone();
        next.run = run.clone();
        next.updated_at = now;
        if let Some(ev) = event {
            next.record_event(now, ev);
        }
        self.save_ledger(&mut next)?;
        self.run = run;
        Ok(())
    }

    /// Append one full-fidelity line to `raw.jsonl`, rotating to a single `.1` generation
    /// FIRST if the file is at/over `max_bytes`. Size-check-then-rename-then-append (the
    /// `append_decision_note` style; there is no append-atomic primitive, so a crash
    /// mid-`writeln` can tear the last line — readers must parse leniently). Returns `Err`
    /// on any I/O failure; the caller error-ISOLATES it (a side-file failure must never fail
    /// the state.json write).
    fn append_raw(&self, line: &str, max_bytes: u64) -> Result<()> {
        use std::io::Write as _;
        let path = self.paths.raw_jsonl();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("create_dir_all {}", dir.display()))?;
        }
        if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) >= max_bytes {
            // Best-effort rotation: on failure we simply keep appending to the current file.
            let _ = std::fs::rename(&path, self.paths.raw_jsonl_rotated());
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("open {}", path.display()))?;
        writeln!(f, "{line}").with_context(|| format!("append {}", path.display()))?;
        Ok(())
    }

    /// Append a source-attributed line to `decisions.md` for a NOTABLE decision only
    /// (`Escalated`/`Stalled`; everything else is `raw.jsonl`-only). Rotates to a single
    /// `.1` generation at `DECISIONS_MD_MAX_BYTES`. Line format: `- {epoch} pmd {kind}:
    /// {summary}`. Error-isolated by the caller.
    fn append_decision_md(
        &self,
        now: Epoch,
        kind: crate::job::DecisionKind,
        summary: Option<&str>,
    ) -> Result<()> {
        use crate::job::DecisionKind;
        use std::io::Write as _;
        if !matches!(kind, DecisionKind::Escalated | DecisionKind::Stalled) {
            return Ok(());
        }
        let path = self.paths.decisions();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("create_dir_all {}", dir.display()))?;
        }
        if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) >= DECISIONS_MD_MAX_BYTES {
            let _ = std::fs::rename(&path, self.paths.decisions_rotated());
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("open {}", path.display()))?;
        writeln!(
            f,
            "- {now} pmd {}: {}",
            kind.as_str(),
            summary.unwrap_or("").trim()
        )
        .with_context(|| format!("append {}", path.display()))?;
        Ok(())
    }

    /// Record the live persistent-session handle in `driver.json` (best-effort
    /// observability + the crash-recovery handle written BEFORE the ledger `run`
    /// flip). For the persistent model the handle is session-scoped: `seq` is a stable
    /// `0` and `deadline` is vestigial (a restart re-launches by name, not by seq).
    fn write_driver_running(&self, seq: u64, session: &str, now: Epoch, deadline: Epoch) {
        let _ = state::write_driver(
            &self.paths,
            &DriverState {
                step_id: seq,
                pane: session.to_string(),
                spawned_at: now,
                deadline,
                ended_at: None,
                exit_code: None,
                exit_reason: ExitReason::Running,
                consecutive_failures: 0,
                observed_at: now,
            },
        );
    }

    /// Record a session's terminal fate in `driver.json` (best-effort).
    ///
    /// A GONE SESSION IS NOT RECORDED: `write_atomic` does `create_dir_all`, so this write
    /// would RESURRECT a state directory a removal just purged, holding a fate nobody can read.
    /// Absence of the DIRECTORY is the test, not of `driver.json` — the `Running` handle must
    /// keep creating it, because a relaunch writes the handle before the ledger and a crash
    /// between the two must stay recoverable.
    fn write_driver_end(
        &self,
        seq: u64,
        session: &str,
        reason: ExitReason,
        exit_code: Option<i32>,
        now: Epoch,
    ) {
        if !self.paths.state_dir().is_dir() {
            return;
        }
        let _ = state::write_driver(
            &self.paths,
            &DriverState {
                step_id: seq,
                pane: session.to_string(),
                spawned_at: 0,
                deadline: 0,
                ended_at: Some(now),
                exit_code,
                exit_reason: reason,
                consecutive_failures: 0,
                observed_at: now,
            },
        );
    }

    /// A kill this caller may act on, or an error naming what was not proved.
    ///
    /// `terminate` answering `Ok` IS NOT PROOF: `Killed::Unconfirmed` means nothing answered at that
    /// address, so the pane may still be running. [`JobScheduler::abort`] exists to stop the agent
    /// editing and then RECORDS AN END, and recording an end that did not happen is the same class of
    /// lie as publishing `cancelled` for a live child. Both of `abort`'s callers in `daemon::mod`
    /// already treat an `Err` conservatively — one keeps the runner for a later retry, the other
    /// refuses to rebuild a driver over a root it could not stop — so refusing here strands nothing.
    ///
    /// Deliberately NOT applied to the decider-consult reaps in `supervisor.rs` and `fallback.rs`:
    /// those leak a short-lived pane rather than destroying work or answering a parent, which is a
    /// different cost and wants its own evidence. → `docs/review-backlog.md`.
    /// → `docs/decisions.md`, "a kill nobody answered is not a kill".
    fn settled_kill(driver: &dyn Driver, session: &str) -> Result<()> {
        if driver.terminate(session)?.kill_is_settled() {
            return Ok(());
        }
        anyhow::bail!(
            "nothing proved the terminal {session} was killed, so its end was not recorded"
        )
    }

    /// Stop the persistent session immediately (used when a human closes the
    /// session). Terminates the unified terminal so the agent cannot keep editing
    /// — plus any stray ephemeral `pmj-<seq>` worker still named in a pre-upgrade
    /// `Running` handle — records the end, and returns to Idle.
    pub fn abort(&mut self, driver: &dyn Driver, clock: &dyn Clock) -> Result<()> {
        self.interrupt_advice(driver, clock.now(), "the managed session was removed")?;
        if let JobRun::Running { seq, session, .. } = self.run.clone() {
            Self::settled_kill(driver, &session)?;
            self.write_driver_end(seq, &session, ExitReason::Failed, None, clock.now());
        }
        let session = self.loop_session();
        Self::settled_kill(driver, &session)?;
        self.write_driver_end(0, &session, ExitReason::Failed, None, clock.now());
        self.run = JobRun::Idle;
        Ok(())
    }

    pub fn interrupt_advice(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        reason: &str,
    ) -> Result<()> {
        let seq = self
            .advise
            .as_ref()
            .map(|inflight| inflight.parked.seq)
            .or_else(|| self.advise_orphaned.as_ref().map(|parked| parked.seq));
        let Some(seq) = seq else {
            return Ok(());
        };
        if let Some(inflight) = self.advise.as_ref() {
            driver.terminate(&inflight.handle.session)?;
        } else {
            let session = tmux::supervisor_session_name(&self.project_id, &self.work_dir, seq);
            driver.terminate(&session)?;
        }
        let live = self.advise.take();
        let orphaned = self.advise_orphaned.take();
        let persisted = if let Some(mut current) = job::load(&self.paths)? {
            current.finish_decider_run(
                seq,
                now,
                job::DeciderOutcome::Interrupted {
                    reason: reason.to_string(),
                },
            );
            current.updated_at = now;
            self.save_ledger(&mut current)
        } else {
            Ok(())
        };
        if let Err(error) = persisted {
            self.advise = live;
            self.advise_orphaned = orphaned;
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
