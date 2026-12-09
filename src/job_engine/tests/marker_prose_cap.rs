//! The bound on the prose the disposer KEEPS: `last_status`, `last_plan` and the situation's
//! status are stored in `cap_detail` form, and the staleness streak compares that same form.

use super::*;
use crate::job::cap_detail;

/// Dispose one `working` bump carrying `status`/`next_step` as JSON string bodies (so a caller
/// can pass an escaped `\n`). Decreasing `age_s` keeps successive mtimes distinct.
fn dispose(fx: &mut Fx, sess: &str, seq: u64, status: &str, next_step: &str, age_s: u64) {
    write_marker(
        fx,
        &format!(
            r#"{{"seq":{seq},"state":"working","status":"{status}","next_step":"{next_step}"}}"#
        ),
    );
    backdate_marker(fx, age_s);
    fx.driver.set_tail(sess, IDLE_PANE);
    fx.clock.advance(300 + BUSY_RECHECK_S);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
}

#[test]
fn an_oversized_status_and_plan_are_stored_capped() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    let long = "x".repeat(4000);
    let capped = cap_detail(long.clone());
    assert!(
        capped.chars().count() < long.chars().count(),
        "the cap must actually cut 4000 chars, or this test proves nothing"
    );
    dispose(&mut fx, &sess, 1, &long, &long, 5);
    let l = ledger(&fx);
    for (field, kept) in [
        ("last_status", l.last_status.as_deref()),
        ("last_plan", l.last_plan.as_deref()),
        (
            "situation.status",
            l.situation.as_ref().and_then(|s| s.status.as_deref()),
        ),
    ] {
        assert_eq!(
            kept,
            Some(capped.as_str()),
            "{field} is not stored in `cap_detail` form"
        );
    }
}

#[test]
fn a_multiline_restatement_still_accrues_the_staleness_streak() {
    // `cap_detail` one-lines unconditionally, so the FO-1 comparison must read the STORED form
    // on BOTH sides: against the raw report a multi-line status could never equal the prior and
    // the streak would reset for ever.
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    dispose(
        &mut fx,
        &sess,
        1,
        "indexing\\nstill",
        "wire it\\nthen test",
        9,
    );
    assert_eq!(
        ledger(&fx).stale_plan_streak,
        0,
        "the first report has no prior to repeat"
    );
    dispose(
        &mut fx,
        &sess,
        2,
        "indexing\\nstill",
        "wire it\\nthen test",
        8,
    );
    let l = ledger(&fx);
    // GREEN BEFORE THE CAP TOO, and deliberately kept: before it, BOTH sides of the comparison
    // were raw, so a multi-line restatement matched fine. What this pins is that the cap did not
    // BREAK it — the half-applied state (storage capped, comparison raw) is what would fail, and
    // the assertion below is the one that catches that half.
    assert_eq!(
        l.stale_plan_streak, 1,
        "an identical restatement is stale however it was wrapped"
    );
    assert_eq!(
        l.last_plan.as_deref(),
        Some("wire it then test"),
        "the stored plan is one line"
    );
}
