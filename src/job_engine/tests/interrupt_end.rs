//! An Esc ends a claude turn with `Interrupt` and no `Stop`. Its hook appends the turn-end byte,
//! so the turn-in-progress hold lifts at once instead of waiting for the stall backstop.

use super::*;

fn run_interrupt_hook(fx: &Fx) {
    let settings = crate::worker::claude_turn_hook_settings(&fx.paths.turn_signal(), true);
    let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
    let cmd = settings["hooks"]["Interrupt"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(
        std::process::Command::new("sh")
            .args(["-c", cmd])
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn an_interrupted_turn_releases_the_hold_without_the_backstop() {
    let (mut fx, sess) = marker_fx(Tier::Standard, |_| {});
    fx.sched.turns_at_nudge = Some(3);
    grow_turn_signal(&fx, 3);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    fx.clock.advance(BUSY_RECHECK_S);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        fx.driver.sent_keys().is_empty(),
        "the nudged turn is still running"
    );

    run_interrupt_hook(&fx);
    fx.clock.advance(BUSY_RECHECK_S);
    tick_confirmed(&mut fx);
    let sent = fx.driver.sent_keys();
    assert_eq!(
        sent.len(),
        1,
        "the Esc ended the turn, so the idle screen may be nudged"
    );
    assert_eq!(sent[0].0, sess);
}
