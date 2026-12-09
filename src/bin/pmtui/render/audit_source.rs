//! Where the audit overlay's four lists come from, for one row on either machine.
//!
//! A LOCAL row reads its own `ProjectView`, which `read_agent_loop` filled off the ledger. A
//! REMOTE row has no ledger here, so it reads the document its own host answered with, which `v`
//! fetched and `App::remote_audit` holds while the overlay is open.
//!
//! ONE resolver, because the rule it encodes has cost a bug elsewhere: the row is `(host, id)` and
//! never the id alone. Two machines can hold the same id, and `row_order` sorts local first — so
//! `find(|v| v.id == id)` answered with THIS machine's row every time, which is how `d` once
//! purged a local namesake's state. Both renderers took that shape before the overlay could open
//! on a far row at all.

use crate::*;

/// The lists one audit overlay draws, borrowed from whichever side owns them.
pub(crate) struct AuditSource<'a> {
    /// The machine the OVERLAY captured, straight from the mode — NOT re-derived from `view`.
    /// `view` is `None` as soon as the row leaves the listing (the far human closed it, the host
    /// was dropped from `pmtui.json`, one poll omitted it), and `refresh` runs every idle tick: a
    /// title taking the host from `view` collapsed to a bare id while the body kept drawing that
    /// host's decisions. The mode is the authority for the stash key, so it is the authority for
    /// the title. Found by review.
    pub(crate) host: Option<&'a str>,
    /// The ROW itself, for the header: its posture, next action and decider settings. Resolved by
    /// `(host, id)` like everything else here, and present for a remote row too — a far row has a
    /// view built from the listing, just no ledger.
    pub(crate) view: Option<&'a ProjectView>,
    pub(crate) runs: &'a [job::DeciderRun],
    pub(crate) events: &'a [job::AutopilotEvent],
    pub(crate) queue: &'a [job::QueuedAdvice],
    pub(crate) traces: &'a [job::TurnTrace],
    /// The live consult, which only a LOCAL row can have: it is a fact about this machine's pmd.
    pub(crate) inflight: Option<&'a job::ParkedAdvice>,
    /// How many entries each list really had. EQUAL to the drawn lengths for a local row, and
    /// per list rather than one document-wide flag — the overlay draws ONE list per tab, so a
    /// shared flag made the Turns tab say "0 (newest only)" when only the decisions were cut.
    /// Carried WHOLE: the queue's own count is drawn too, and a cut event list shows on neither
    /// tab without it.
    pub(crate) totals: agent_manager::view::AuditTotals,
    /// The decider the session is configured with, and its pmd's counters — the overlay HEADER.
    /// For a far row these come over the wire; reading this machine's view instead printed
    /// "unknown/(default) · idle" and "disposed 0" above a list of real decisions.
    pub(crate) decider_engine: Option<agent_manager::registry::Engine>,
    pub(crate) decider_model: Option<String>,
    pub(crate) digest: job::DecisionCounters,
}

impl<'a> AuditSource<'a> {
    /// Resolve the row named by `(host, id)`. Empty when neither side has anything — a session pmd
    /// has not acted on yet, which is what the overlay already showed for a fresh local row.
    pub(crate) fn of(app: &'a App, host: Option<&'a str>, id: &str) -> Self {
        let view = app
            .projects
            .iter()
            .find(|view| view.host.as_deref() == host && view.id == id);
        if let Some(host) = host {
            // KEYED ON THE ROW IT WAS FETCHED FOR. A stash that merely held "the last audit" would
            // draw one machine's decisions under another's title after the selection moved.
            let audit = app
                .remote_audit
                .as_ref()
                .filter(|((h, i), _)| h.as_deref() == Some(host) && i == id)
                .map(|(_, audit)| audit);
            return Self {
                view,
                host: Some(host),
                runs: audit.map(|a| a.decider_runs.as_slice()).unwrap_or(&[]),
                events: audit.map(|a| a.autopilot_events.as_slice()).unwrap_or(&[]),
                queue: audit.map(|a| a.advice_queue.as_slice()).unwrap_or(&[]),
                traces: audit.map(|a| a.turn_trace.as_slice()).unwrap_or(&[]),
                inflight: None,
                totals: audit.map(|a| a.totals).unwrap_or_default(),
                decider_engine: audit.and_then(|a| a.decider_engine),
                decider_model: audit.and_then(|a| a.decider_model.clone()),
                digest: audit.map(|a| a.digest).unwrap_or_default(),
            };
        }
        let project = view;
        Self {
            view,
            host: None,
            runs: project.map(|v| v.decider_runs.as_slice()).unwrap_or(&[]),
            events: project
                .map(|v| v.autopilot_events.as_slice())
                .unwrap_or(&[]),
            queue: project.map(|v| v.advice_queue.as_slice()).unwrap_or(&[]),
            traces: project.map(|v| v.turn_trace.as_slice()).unwrap_or(&[]),
            inflight: project.and_then(|v| v.advice_inflight.as_ref()),
            // The whole ledger is here, so nothing was cut and every total equals its list.
            totals: project
                .map(|v| agent_manager::view::AuditTotals {
                    decider_runs: v.decider_runs.len(),
                    autopilot_events: v.autopilot_events.len(),
                    advice_queue: v.advice_queue.len(),
                    turn_trace: v.turn_trace.len(),
                })
                .unwrap_or_default(),
            decider_engine: project.and_then(|v| v.decider_engine),
            decider_model: project.and_then(|v| v.decider_model.clone()),
            digest: project.map(|v| v.decision_digest).unwrap_or_default(),
        }
    }
}

impl AuditSource<'_> {
    /// Were either of the DECISIONS tab's two sources cut? That tab draws runs and decision events
    /// merged, so its row count cannot be compared with one list's total — `counted` on those two
    /// populations printed a bare "130" for 120 runs plus 30 events, hiding a real cut.
    pub(crate) fn decisions_cut(&self) -> bool {
        self.totals.decider_runs > self.runs.len() || self.events_cut()
    }

    /// Was the EVENT list cut? The Turns tab draws events beside its turns but counts only the
    /// turns, so without this a cut event list showed on one tab and vanished on the other — the
    /// mirror of the bug per-list totals were added to fix.
    pub(crate) fn events_cut(&self) -> bool {
        self.totals.autopilot_events > self.events.len()
    }
}
