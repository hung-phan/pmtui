//! Reading the turn-end signal's health — the one rule `pmd doctor` reports and the report-debt
//! backstop acts on.
//!
//! The whole value of this classifier is that it REFUSES to diagnose what it cannot prove: a fresh
//! session and a dead hook look identical from the file alone, and only the report count separates
//! them. Most of what is pinned here is therefore the absence of a finding.

use std::fs;

use tempfile::tempdir;

use crate::state::{TURN_SIGNAL_LAG_MAX, TurnSignalHealth, turn_signal_health};

/// A missing signal with few reports is a NEW session, not a broken hook. Pinned at the boundary
/// itself, because one off-by-one here turns every young session into a false alarm.
#[test]
fn no_signal_and_few_reports_is_a_fresh_session() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("turn-complete");

    assert_eq!(turn_signal_health(&path, 0), TurnSignalHealth::Fresh);
    assert_eq!(
        turn_signal_health(&path, TURN_SIGNAL_LAG_MAX),
        TurnSignalHealth::Fresh,
        "the lag allowance is inclusive"
    );
    assert!(
        !turn_signal_health(&path, TURN_SIGNAL_LAG_MAX).is_blind(),
        "and a fresh session is never reported as blinding pmd"
    );
}

/// ONE REPORT PAST THE ALLOWANCE is the first point at which a missing file means something: the
/// worker cannot have reported more times than it finished turns.
#[test]
fn no_signal_with_many_reports_is_a_hook_that_never_fired() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("turn-complete");

    let health = turn_signal_health(&path, TURN_SIGNAL_LAG_MAX + 1);
    assert_eq!(
        health,
        TurnSignalHealth::NeverFired {
            reports: TURN_SIGNAL_LAG_MAX + 1
        }
    );
    assert!(health.is_blind());
}

/// A SIGNAL IN STEP WITH THE REPORTS is healthy, and stays healthy across the allowance — a turn ends
/// before its notification lands, so a small lead is the ordinary race, not a fault.
#[test]
fn a_signal_keeping_pace_with_the_reports_is_healthy() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("turn-complete");
    fs::write(&path, vec![b'x'; 10]).unwrap();

    assert_eq!(
        turn_signal_health(&path, 10),
        TurnSignalHealth::Healthy { turns: 10 }
    );
    assert_eq!(
        turn_signal_health(&path, 10 + TURN_SIGNAL_LAG_MAX),
        TurnSignalHealth::Healthy { turns: 10 },
        "a lead within the allowance is still healthy"
    );
    assert!(!turn_signal_health(&path, 10).is_blind());
}

/// MORE REPORTS THAN TURNS BY MORE THAN THE ALLOWANCE is the intermittent hook measured in the wild:
/// `turn-complete` advanced once across roughly seven accepted reports on a live session.
#[test]
fn a_signal_far_behind_the_reports_is_an_intermittent_hook() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("turn-complete");
    fs::write(&path, b"x").unwrap();

    let health = turn_signal_health(&path, 7);
    assert_eq!(
        health,
        TurnSignalHealth::Partial {
            turns: 1,
            reports: 7
        }
    );
    assert!(health.is_blind());
}

/// A SIGNAL AHEAD OF THE REPORTS IS NOT A FAULT. The worker reports at its own decision points, not
/// once per turn, so turns legitimately outrun reports by any margin — and the subtraction must not
/// wrap into a false `Partial` when it does.
#[test]
fn more_turns_than_reports_is_healthy_rather_than_underflowing() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("turn-complete");
    fs::write(&path, vec![b'x'; 500]).unwrap();

    assert_eq!(
        turn_signal_health(&path, 0),
        TurnSignalHealth::Healthy { turns: 500 }
    );
}

/// AN ODD INODE IN PLACE OF THE SIGNAL NEVER PANICS: a tick must not fail over a diagnostic.
#[test]
fn a_directory_in_place_of_the_signal_is_classified_without_panicking() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("turn-complete");
    fs::create_dir(&path).unwrap();

    let health = turn_signal_health(&path, 0);
    assert!(
        !health.is_blind(),
        "no reports means no finding, whatever the inode is: {health:?}"
    );
}

/// A 1% SHORTFALL IS NOT A BROKEN HOOK, and the absolute slack alone said it was.
///
/// `TURN_SIGNAL_LAG_MAX` is an absolute gap against two LIFETIME counters that normally advance
/// 1:1, so the gap never shrinks in steady state: six missed notifications across a whole session
/// classified it `Partial` for ever. This repo's own fixture comment records a live 661 against 668
/// (`src/doctor/tests/checks.rs`), and at the report-debt ceiling `Partial` made `drive` tell the
/// human "pmd misses most turn ends … restart the session" — a cause it cannot prove from a lifetime
/// count, and a remedy that fixes nothing when the deficit is stale. That wording is gone too; this
/// test owns the classifier, `awaiting_report_exit.rs` owns the sentence.
/// → `docs/decisions.md`, "a shortfall is a ratio, not a count".
#[test]
fn a_long_session_missing_one_percent_of_its_turns_is_healthy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("turn-complete");

    // THE MEASURED SHAPE. 7 missed out of 668 is past the absolute slack of 5 and nowhere near the
    // ratio, so the old rule called it Partial and the new one calls it what it is.
    std::fs::write(&path, vec![b'x'; 661]).unwrap();
    assert_eq!(
        turn_signal_health(&path, 668),
        TurnSignalHealth::Healthy { turns: 661 },
        "a 1% shortfall over a long session is not an intermittent hook"
    );
    assert!(!turn_signal_health(&path, 668).is_blind());

    // AND A GENUINELY INTERMITTENT HOOK STILL READS AS ONE. 1 against 20 is the shape the existing
    // ceiling test uses, and the absolute floor is what keeps a short session diagnosable at all.
    std::fs::write(&path, vec![b'x'; 1]).unwrap();
    assert_eq!(
        turn_signal_health(&path, 20),
        TurnSignalHealth::Partial {
            turns: 1,
            reports: 20
        },
        "95% missing is exactly what Partial is for"
    );

    // THE BOUNDARY, stated so a later edit to either constant has to face it: at 100 reports the
    // ratio needs 20 missed, so 80 turns is blind and 81 is not. (The first draft of this asserted
    // 81 and 82 — 19 and 18 missed — and failed, which is the test doing its job.)
    std::fs::write(&path, vec![b'x'; 80]).unwrap();
    assert!(
        turn_signal_health(&path, 100).is_blind(),
        "20 of 100 missed is exactly the ratio"
    );
    std::fs::write(&path, vec![b'x'; 81]).unwrap();
    assert!(
        !turn_signal_health(&path, 100).is_blind(),
        "19 of 100 missed is under it"
    );
}
