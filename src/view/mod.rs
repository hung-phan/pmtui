//! Read-only project view for the TUI. Derives a glanceable row from a
//! project's `.project-state/` files. The TUI polls this and writes files for
//! actions; it never talks to the daemon directly (files are the source of
//! truth), so it works whether or not `pmd` is running.
//!
//! This file owns the [`ProjectView`] shape itself; `agent_loop` derives it for a
//! `Mode::AgentLoop` session from its per-session ledger ([`ProjectView::read_agent_loop`]).

use crate::clock::Epoch;
use crate::job::{AutopilotEvent, DeciderRun, DecisionCounters, ParkedAdvice, QueuedAdvice};
use crate::registry::{Engine, Mode};
use crate::state::{self, Tier};

mod agent_loop;
mod audit;
mod summary;

pub use audit::{AUDIT_MAX, AuditTotals, SessionAudit};
pub use summary::SessionSummary;

/// A glanceable posture for the dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    Fresh,
    Working,
    Monitoring,
    NeedsYou,
    Running,
    Stuck,
    Done,
}

impl Posture {
    pub fn label(self) -> &'static str {
        match self {
            Posture::Fresh => "fresh",
            Posture::Working => "working",
            Posture::Monitoring => "monitoring",
            Posture::NeedsYou => "needs you",
            Posture::Running => "running",
            Posture::Stuck => "stuck",
            Posture::Done => "done",
        }
    }

    pub fn needs_attention(self) -> bool {
        matches!(self, Posture::NeedsYou | Posture::Stuck)
    }

    /// The exact inverse of [`Posture::label`], for reading a posture back off a remote listing.
    /// A round-trip test over every variant keeps the two from drifting. `None` for a word this
    /// build does not know — a NEWER remote pmtui — reported as unknown rather than guessed,
    /// because guessing `Fresh` for `needs you` would hide the row a human must see.
    pub fn from_label(label: &str) -> Option<Posture> {
        match label {
            "fresh" => Some(Posture::Fresh),
            "working" => Some(Posture::Working),
            "monitoring" => Some(Posture::Monitoring),
            "needs you" => Some(Posture::NeedsYou),
            "running" => Some(Posture::Running),
            "stuck" => Some(Posture::Stuck),
            "done" => Some(Posture::Done),
            _ => None,
        }
    }
}

/// Everything the TUI shows for one project.
#[derive(Debug, Clone)]
pub struct ProjectView {
    pub id: String,
    /// The REMOTE host this session lives on, as it is shown on screen; `None` means local.
    ///
    /// A FIELD ON THE VIEW rather than a lookup beside it, because `refresh` runs
    /// `sort_by(row_order)` and then `arrange_lineage` — any parallel vec keyed by row index is
    /// reordered out from under itself, and a row that drew another host's name would be worse
    /// than no host at all. It is also the one gate every remote refusal reads: a remote row has
    /// no local `pmd`, no local state directory and no pane this process may type into.
    pub host: Option<String>,
    /// Optional human-readable label from the registry. Runtime actions still use [`Self::id`].
    pub display_name: Option<String>,
    /// Human-owned task title or fallback intent shown by the Task view.
    pub work_summary: Option<String>,
    /// Project-directory basename shown as compact Task metadata.
    pub project_name: Option<String>,
    /// Source managed-session id when this row was created by `f`.
    pub forked_from: Option<String>,
    /// Whether this row is a fork that never captured its own conversation (set by pmtui
    /// `refresh`). Such a row refuses to start by any route, so only deleting it applies.
    pub incomplete_fork: bool,
    /// Spawn lineage: the raw id of the session whose agent requested this row.
    pub spawned_by: Option<String>,
    /// [`Self::spawned_by`] as the dashboard shows it: the parent row's display label, or the
    /// raw id once the parent row is gone (set by pmtui `refresh`).
    pub spawned_by_label: Option<String>,
    /// Whether the spawn broker still owes this disabled row its one launch
    /// ([`crate::registry::ProjectEntry::is_staged_spawn`], set by pmtui `refresh`). Such a row
    /// reads `starting…` where a paused row reads `paused`; it is never an
    /// [`Self::incomplete_fork`].
    pub spawn_staged: bool,
    /// Whether this row is a spawned JOB ([`crate::registry::ProjectEntry::is_job`], filled in by
    /// pmtui `refresh`). A job's pane is a machine-readable event stream, not prose, so the preview
    /// renders its `job.log` instead of capturing the pane — and its lifecycle keys (resume, restart,
    /// Message) are refused. Distinct from [`Self::spawned_by`], which a chat child carries too.
    pub job: bool,
    /// The commit a JOB left on its own branch, when it ran in a worktree and committed something.
    /// `Some` is what makes `a` (Apply) available: there is work to bring into the human's checkout.
    pub job_commit: Option<String>,
    /// The branch that commit is on, for the confirmation and the status line.
    pub job_branch: Option<String>,
    pub enabled: bool,
    pub tier: Option<Tier>,
    pub posture: Posture,
    pub next_action: String,
    pub step_id: u64,
    pub last_activity: Option<Epoch>,
    pub stops: Vec<state::Stop>,
    /// When the OLDEST currently-open stop was first posted (`OpenStop.first_posted`),
    /// or `None` when nothing is open.
    ///
    /// It has been on disk since day one and was rendered nowhere: `agent_loop_stops`
    /// maps `OpenStop` to `state::Stop`, which has no timestamp, so the fact dropped
    /// out. Nothing anywhere said a decision had been waiting three hours, and `!!`
    /// looked identical for one stop and for five.
    pub oldest_stop_since: Option<Epoch>,
    /// The heartbeat the ledger carries, for the row's state line. `None` means the ledger did not
    /// name one, which the row reads as the harness default exactly as the preview head does —
    /// `job_engine::DEFAULT_CADENCE_S` — and shows only for a row something drives, because a
    /// cadence on an undriven row promises a nudge nothing will send.
    pub cadence_s: Option<u64>,
    pub mode: Mode,
    /// Which CLI it runs.
    pub engine: Option<Engine>,
    /// Whether this row's OWN session tmux is currently alive (checked against tmux by the
    /// caller, not derived from files). For a `Tier::Standard` row it is the
    /// project terminal, set in pmtui `refresh`. `status_category` buckets on this
    /// field: live ⇒ running `●`, else idle `○`. Left `false` for Autopilot rows (they
    /// bucket on their pmd-maintained ledger posture).
    pub session_live: bool,
    /// Whether a human client is attached or in the short attach-intent window.
    /// pmd defers input while this is true and resumes automatically on detach.
    pub human_attached: bool,
    /// Whether this session's agent is WORKING (`Some(true)`) or idle at its prompt
    /// (`Some(false)`); `None` when it cannot be told, which the display treats as running.
    /// Autopilot: the live `turn_signal` size against the ledger's `turn_count_at_nudge`.
    /// Standard: pmtui `refresh` classifies the pane behind the same two-observation stability gate.
    pub agent_working: Option<bool>,
    /// The most recent autopilot decisions `pmd` recorded on this session's ledger — the
    /// AUTOPILOT feed the preview renders so a driven row shows WHAT the daemon did
    /// (nudged / held / reported / escalated / …), not only the agent's own pane. Copied
    /// verbatim from [`crate::job::AgentLoopState::events`] in [`ProjectView::read_agent_loop`];
    /// empty for every non-agent-loop row and for a session pmd has not touched yet.
    pub autopilot_events: Vec<AutopilotEvent>,
    /// Bounded pmd-owned heartbeat turns correlated to accepted worker reports.
    pub turn_trace: Vec<crate::job::TurnTrace>,
    /// Lifetime decision counters and structured decider audit, copied from the pmd-owned ledger.
    pub decision_digest: DecisionCounters,
    pub advice_inflight: Option<ParkedAdvice>,
    /// Whether the deterministic `pmsup-*` terminal for [`Self::advice_inflight`] is live.
    /// Durable consult debt alone means pending recovery, not that a decider is still running.
    pub decider_live: bool,
    pub advice_queue: Vec<QueuedAdvice>,
    pub decider_runs: Vec<DeciderRun>,
    /// Configured decider selection. `None` only when config is absent or unreadable.
    pub decider_engine: Option<Engine>,
    pub decider_model: Option<String>,
    /// The daily appointment from `config.json`; `None` on a remote row, whose listing carries none.
    pub schedule: Option<state::Schedule>,
    /// pmd's latch for [`Self::schedule`], read only.
    pub schedule_fired_day: Option<i64>,
}

impl ProjectView {
    pub fn label(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.id)
    }
}

/// Cycle a tier for the TUI "change tier" control. The dial is a two-level
/// toggle: `Standard` (collaborative) ↔ `Autopilot` (hands-off).
pub fn next_tier(t: Tier) -> Tier {
    match t {
        Tier::Autopilot => Tier::Standard,
        Tier::Standard => Tier::Autopilot,
    }
}

/// Reverse of [`next_tier`] (for a left/right control). With only two levels
/// this is symmetric with [`next_tier`].
pub fn prev_tier(t: Tier) -> Tier {
    match t {
        Tier::Autopilot => Tier::Standard,
        Tier::Standard => Tier::Autopilot,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "tests/codex_monitoring.rs"]
mod codex_monitoring_tests;

#[cfg(test)]
#[path = "tests/summary.rs"]
mod summary_tests;

#[cfg(test)]
#[path = "tests/audit.rs"]
mod audit_tests;
