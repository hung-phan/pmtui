//! The frame loop of `pmtui broker`: the spawn broker's two rates with nothing drawn.

use std::time::Duration;

use crate::app::App;
use crate::app::spawning::READINESS_GAP_MS;
use crate::event_dispatch::REFRESH_MS;

/// Why the loop stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// `pause` asked it to. The production pause never does; a test does.
    Asked,
    /// Draining, and a pass held WITH the lease found nothing outstanding.
    Drained,
    /// Draining, and another process holds the broker lease, so the work is already somebody's.
    Contended,
    /// Draining, and a dashboard asked for the lease. Outstanding work is left where the next
    /// broker finds it — which is on disk, so the dashboard taking over resumes it.
    HandedOver,
}

/// Run until `pause` answers `false`, or — when `drain` — until this broker owes the registry
/// nothing.
///
/// THE DEBT IS ONLY READ AFTER A REFRESH, because `refresh` is the pass that discovers requests,
/// harvests finished children and answers orphan receipts. Reading it after `step_spawns` alone
/// would call a registry drained on the strength of a queue that nothing had yet filled.
///
/// It never drains a pending update check: a broker must not self-exec and drop its lease.
pub(crate) fn run(
    app: &mut App,
    now_ms: &dyn Fn() -> u128,
    drain: bool,
    pause: &mut dyn FnMut(Duration) -> bool,
) -> Stopped {
    let mut last_refresh = now_ms();
    loop {
        app.step_spawns();
        // CONTENTION IS NOT DRAINAGE. Without the lease this process advances nothing, so waiting
        // would only hold a second idle program open; whoever holds it is doing the work. pmd's
        // launcher re-attempts from the request directory, which is what covers the interleaving
        // where the holder exits a moment later with the request still unserviced.
        if drain && !app.is_spawn_broker() {
            return Stopped::Contended;
        }
        if now_ms().saturating_sub(last_refresh) >= REFRESH_MS {
            app.refresh();
            if drain {
                // HANDED OVER HERE AND NOWHERE ELSE. This is after `refresh`, which finishes the
                // harvest, so the lease is never dropped mid-harvest or between a claim and its
                // launch — the two windows where letting go loses a run. A request that arrived
                // mid-frame is simply read on the next one.
                if app.asked_to_hand_over() {
                    app.status = "handing the broker lease to a dashboard".into();
                    app.record_status();
                    return Stopped::HandedOver;
                }
                // SAID BEFORE IT IS RECORDED, so a drain that lingers leaves the reason where a
                // person looking for their unrun task will find it.
                match app.broker_debt().why() {
                    None => return Stopped::Drained,
                    Some(why) => app.status = format!("draining: {why}"),
                }
            }
            app.record_status();
            last_refresh = now_ms();
        }
        if !pause(Duration::from_millis(READINESS_GAP_MS as u64)) {
            return Stopped::Asked;
        }
    }
}

/// The production pause, which never asks the loop to stop.
pub(crate) fn sleep(gap: Duration) -> bool {
    std::thread::sleep(gap);
    true
}
