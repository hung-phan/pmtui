//! Tests for the published decision audit: what crosses the wire for a row on another machine.

use crate::job::{self, AgentLoopState};
use crate::view::{AUDIT_MAX, SessionAudit};

/// A ledger with a DIFFERENT number in each list, so no projection field can read another's
/// source and still pass: `turn_trace: newest(&l.decider_runs)` compiled and passed the whole
/// suite while every list here held the same count. Found by review.
fn ledger_with(n: usize) -> AgentLoopState {
    let mut l = AgentLoopState::fresh(crate::registry::Engine::Claude, Some(120), 100);
    l.decider_runs = (0..n as u64)
        .map(|seq| job::DeciderRun {
            seq,
            started_at: 100 + seq as i64,
            finished_at: None,
            engine: crate::registry::Engine::Claude,
            model: None,
            target: job::DeciderTarget::Marker,
            question: format!("question {seq}"),
            options: Vec::new(),
            reported_kind: None,
            effect: None,
            policy: job::DeciderPolicy {
                kind: crate::pmstate::StopKind::Ambiguity,
                labelled_risk: crate::state::RiskClass::Low,
                effective_risk: crate::state::RiskClass::Low,
            },
            outcome: job::DeciderOutcome::Consulting,
        })
        .collect();
    l.events = (0..n + 1)
        .map(|i| job::AutopilotEvent {
            at: 200 + i as i64,
            count: 1,
            kind: job::AutopilotEventKind::Reported(Some(format!("status {i}"))),
        })
        .collect();
    l.advice_queue = (0..n + 2)
        .map(|i| job::QueuedAdvice {
            stop_id: format!("stop-{i}"),
            report_seq: i as u64,
            draft: crate::worker::StopDraft {
                kind: crate::pmstate::StopKind::Ambiguity,
                effect: Default::default(),
                question: format!("question {i}"),
                options: Vec::new(),
                context_ref: None,
                risk_class: crate::state::RiskClass::Low,
            },
        })
        .collect();
    l.turn_trace = (0..n + 3)
        .map(|i| job::TurnTrace {
            id: i as u64,
            started_at: 400 + i as i64,
            marker_baseline: 0,
            report_generation_baseline: None,
            trigger: job::TurnTrigger::Heartbeat {
                pending_context: false,
                marker_recovery: false,
            },
            outcome: job::TurnOutcome::AwaitingReport,
        })
        .collect();
    l
}

/// NO LEDGER IS AN EMPTY AUDIT, not an error. A session pmd has not acted on yet has nothing to
/// review, which is exactly what the overlay shows for a fresh LOCAL row — so the far row must
/// read the same rather than reporting a failure a human cannot act on.
#[test]
fn a_session_with_no_ledger_has_an_empty_audit() {
    let audit = SessionAudit::of("alpha", None, None);
    assert_eq!(audit.id, "alpha");
    assert!(audit.decider_runs.is_empty() && audit.autopilot_events.is_empty());
    assert!(audit.turn_trace.is_empty() && audit.advice_queue.is_empty());
    assert!(
        !audit.truncated(),
        "nothing was cut, because there was nothing"
    );
}

/// EVERYTHING CROSSES WHEN IT FITS, and `truncated` stays false — a flag that was always set would
/// make the overlay's "(newest only)" note meaningless.
#[test]
fn an_audit_under_the_bound_crosses_whole() {
    // The longest list is `n + 3`, so this puts THAT one exactly on the bound.
    let l = ledger_with(AUDIT_MAX - 3);
    let audit = SessionAudit::of("alpha", Some(&l), None);
    assert_eq!(audit.turn_trace.len(), AUDIT_MAX);
    assert!(!audit.truncated(), "exactly at the bound is not over it");
    assert_eq!(audit.totals.turn_trace, AUDIT_MAX);
}

/// AND THE NEWEST END IS THE END THAT CROSSES. The overlay tail-follows, so the recent decisions
/// are the ones a human is looking for; keeping the oldest would send a page nobody wants and
/// report it as the audit.
#[test]
fn an_audit_over_the_bound_keeps_the_newest_and_says_so() {
    let l = ledger_with(AUDIT_MAX + 25);
    let audit = SessionAudit::of("alpha", Some(&l), None);
    assert_eq!(
        (
            audit.decider_runs.len(),
            audit.autopilot_events.len(),
            audit.advice_queue.len(),
            audit.turn_trace.len()
        ),
        (AUDIT_MAX, AUDIT_MAX, AUDIT_MAX, AUDIT_MAX),
        "every list is bounded, not just the one the first test drove"
    );
    assert!(audit.truncated(), "the overlay must be able to say so");
    assert_eq!(
        audit.totals.decider_runs,
        AUDIT_MAX + 25,
        "the real total crosses, so each tab can say `100 of 125`"
    );
    assert_eq!(
        audit.totals.turn_trace,
        AUDIT_MAX + 28,
        "each list reports ITS OWN total: one document-wide flag made the Turns tab report a cut \
         when only the decisions were over the bound"
    );
    assert_eq!(
        audit.decider_runs.first().map(|r| r.seq),
        Some(25),
        "the oldest 25 went, not the newest"
    );
    assert_eq!(
        audit.decider_runs.last().map(|r| r.seq),
        Some(AUDIT_MAX as u64 + 24),
        "and the newest is still the last row"
    );
}

/// IT SURVIVES THE WIRE. The whole point is that another machine deserializes this, and the inner
/// types carry `deny_unknown_fields` — so a round trip is the only proof the published shape is
/// one serde can read back.
#[test]
fn an_audit_round_trips_through_json() {
    let l = ledger_with(3);
    let audit = SessionAudit::of("alpha", Some(&l), None);
    // EVERY LIST CARRIES ITS OWN SOURCE, in its own length: 3/4/5/6.
    assert_eq!(
        (
            audit.decider_runs.len(),
            audit.autopilot_events.len(),
            audit.advice_queue.len(),
            audit.turn_trace.len()
        ),
        (3, 4, 5, 6),
        "a field reading another list's source would pass while every length matched"
    );
    assert_eq!(
        (
            audit.totals.decider_runs,
            audit.totals.autopilot_events,
            audit.totals.advice_queue,
            audit.totals.turn_trace
        ),
        (3, 4, 5, 6),
        "and nothing was cut, so each total equals its list"
    );
    let wire = serde_json::to_string(&audit).expect("it serializes");
    let back: SessionAudit = serde_json::from_str(&wire).expect("and reads back");
    assert_eq!(back, audit);
}

/// AND A BUILD THAT KNOWS FEWER FIELDS STILL READS IT. Every list is `#[serde(default)]` and the
/// wrapper does not deny unknown fields, so a fleet mid-upgrade shows an audit rather than an
/// error — the one skew property this type has to have.
#[test]
fn an_audit_missing_a_list_reads_as_empty_rather_than_failing() {
    let back: SessionAudit =
        serde_json::from_str(r#"{"id":"alpha","what_is_this":42}"#).expect("tolerant of both");
    assert_eq!(back.id, "alpha");
    assert!(back.decider_runs.is_empty() && !back.truncated());
}

/// THE HEADER'S DATA COMES FROM THE SESSION'S OWN CONFIG, not from the reader's machine. Without
/// it a far row's overlay printed "unknown/(default) · idle" and "disposed 0" above real far
/// decisions — a header contradicting the body under it.
#[test]
fn the_audit_carries_the_configured_decider_and_the_ledgers_counters() {
    let mut l = ledger_with(2);
    l.digest.disposed = 187;
    l.digest.escalated = 6;
    let config = crate::state::Config {
        autonomy: crate::state::Tier::Autopilot,
        step_timeout_s: 100,
        max_failures: 3,
        stuck_threshold: 3,
        coordinator_lease_s: 60,
        decider_engine: crate::registry::Engine::Codex,
        decider_model: Some("gpt-audit".into()),
        schedule: None,
    };

    let audit = SessionAudit::of("alpha", Some(&l), Some(&config));
    assert_eq!(audit.decider_engine, Some(crate::registry::Engine::Codex));
    assert_eq!(audit.decider_model.as_deref(), Some("gpt-audit"));
    assert_eq!((audit.digest.disposed, audit.digest.escalated), (187, 6));

    // NO CONFIG IS "NOT KNOWN", never a default engine presented as the configured one.
    let none = SessionAudit::of("alpha", Some(&l), None);
    assert_eq!((none.decider_engine, none.decider_model), (None, None));
}
