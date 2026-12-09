//! One session's DECISION AUDIT, as a published document.
//!
//! `v` draws the audit out of `ProjectView`'s `decider_runs`, `autopilot_events` and
//! `advice_queue`, which `read_agent_loop` copies off the local ledger. A row on another machine
//! has no ledger here, so the key could only refuse. This is what crosses instead: the same three
//! lists, read by the OWNING host's own pmtui (`pmtui session --id <id> --audit`) and fetched on
//! demand when the key is pressed.
//!
//! IT IS BOUNDED AND SAYS SO, PER LIST. The lists grow for the life of a session and the whole
//! document crosses one ssh, so only the NEWEST [`AUDIT_MAX`] of each travel, and [`AuditTotals`]
//! carries how many there really were — per list, because the overlay draws ONE per tab and a
//! document-wide flag made the Turns tab say "0 (newest only)". The newest are the right end to
//! keep: the overlay tail-follows.
//!
//! `ProjectView` is never serialized — this is a separate published type with ONE constructor, the
//! same rule `SessionSummary` follows.

use serde::{Deserialize, Serialize};

use crate::job::{
    AgentLoopState, AutopilotEvent, DeciderRun, DecisionCounters, QueuedAdvice, TurnTrace,
};
use crate::registry::Engine;
use crate::state::Config;

/// The most entries of each list that cross the wire.
///
/// IT SITS AT OR ABOVE EVERY LEDGER CAP TODAY, deliberately: `DECIDER_RUNS_MAX` is 50,
/// `ADVICE_QUEUE_MAX` 8, `TURN_TRACE_MAX` 64 and `AUTOPILOT_EVENTS_MAX` exactly 100, so a ledger
/// pmd wrote can never EXCEED this and the WRITER's copy of the bound is a CEILING rather than a
/// routine cut.
/// The copy that does work is the READER's (`parse_remote_audit`): the answer comes from a `pmtui`
/// on another machine, resolved off that machine's PATH, and a stale or hostile one can say
/// anything — the same reason the outbox collector bounds what it reads instead of trusting a
/// write-time limit.
///
/// Raise a ledger cap past this and the cut becomes real, which is why the projection reports
/// [`AuditTotals`] rather than silently shortening a list.
pub const AUDIT_MAX: usize = 100;

/// One session's decision audit, for a dashboard that is not on its machine.
///
/// NO `deny_unknown_fields` and every list defaulted: the far host may be a different build, and a
/// field it does not know must not cost the whole audit. The inner types are the ledger's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionAudit {
    pub id: String,
    /// Structured decider consults, oldest first — the same order the overlay draws.
    #[serde(default)]
    pub decider_runs: Vec<DeciderRun>,
    /// The legacy decision feed, for the events that have no richer audit record.
    #[serde(default)]
    pub autopilot_events: Vec<AutopilotEvent>,
    /// Worker-authored decisions still waiting for a verdict.
    #[serde(default)]
    pub advice_queue: Vec<QueuedAdvice>,
    /// The heartbeat turns behind the `Turns` TAB. Here because the overlay has two tabs and a
    /// projection that fed only one would leave the other silently empty on a remote row.
    #[serde(default)]
    pub turn_trace: Vec<TurnTrace>,
    /// HOW MANY THERE REALLY WERE, per list, so each tab can say "4 of 212" rather than a
    /// document-wide "(newest only)" that is a lie on whichever list was not cut. Always set,
    /// so a local reader comparing them to the drawn lengths gets no note at all.
    #[serde(default)]
    pub totals: AuditTotals,
    /// The decider the far session is CONFIGURED with, and the counters its pmd keeps. The
    /// overlay's header draws these; without them it said "unknown/(default) · idle" and
    /// "disposed 0" above a list of real decisions, which contradicted itself on screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decider_engine: Option<Engine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decider_model: Option<String>,
    #[serde(default)]
    pub digest: DecisionCounters,
}

/// The real length of each list, before the bound cut it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditTotals {
    #[serde(default)]
    pub decider_runs: usize,
    #[serde(default)]
    pub autopilot_events: usize,
    #[serde(default)]
    pub advice_queue: usize,
    #[serde(default)]
    pub turn_trace: usize,
}

impl SessionAudit {
    /// Read `id`'s audit off its own ledger. THE ONE CONSTRUCTOR.
    ///
    /// A missing or unreadable ledger is an EMPTY audit, not an error: a session pmd has not acted
    /// on yet has nothing to review, which is exactly what the local overlay shows for it.
    pub fn of(id: &str, ledger: Option<&AgentLoopState>, config: Option<&Config>) -> Self {
        let decider_engine = config.map(|c| c.decider_engine);
        let decider_model = config.and_then(|c| c.decider_model.clone());
        let Some(l) = ledger else {
            return Self {
                id: id.to_string(),
                decider_runs: Vec::new(),
                autopilot_events: Vec::new(),
                advice_queue: Vec::new(),
                turn_trace: Vec::new(),
                totals: AuditTotals::default(),
                decider_engine,
                decider_model,
                digest: DecisionCounters::default(),
            };
        };
        Self {
            id: id.to_string(),
            decider_runs: newest(&l.decider_runs),
            autopilot_events: newest(&l.events),
            advice_queue: newest(&l.advice_queue),
            turn_trace: newest(&l.turn_trace),
            totals: AuditTotals {
                decider_runs: l.decider_runs.len(),
                autopilot_events: l.events.len(),
                advice_queue: l.advice_queue.len(),
                turn_trace: l.turn_trace.len(),
            },
            decider_engine,
            decider_model,
            digest: l.digest,
        }
    }

    /// Did the bound cut any list? Derived, so it cannot disagree with [`Self::totals`].
    pub fn truncated(&self) -> bool {
        let t = &self.totals;
        t.decider_runs > self.decider_runs.len()
            || t.autopilot_events > self.autopilot_events.len()
            || t.advice_queue > self.advice_queue.len()
            || t.turn_trace > self.turn_trace.len()
    }
}

/// The newest [`AUDIT_MAX`] entries, keeping the list's own order.
fn newest<T: Clone>(all: &[T]) -> Vec<T> {
    all[all.len().saturating_sub(AUDIT_MAX)..].to_vec()
}
