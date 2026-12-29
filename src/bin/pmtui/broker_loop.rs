//! The frame loop of `pmtui broker`: the spawn broker's two rates with nothing drawn.

use std::time::Duration;

use crate::app::App;
use crate::app::spawning::READINESS_GAP_MS;
use crate::event_dispatch::REFRESH_MS;

/// Run until `pause` answers `false`.
///
/// It never drains a pending update check: a broker must not self-exec and drop its lease.
pub(crate) fn run(
    app: &mut App,
    now_ms: &dyn Fn() -> u128,
    pause: &mut dyn FnMut(Duration) -> bool,
) {
    let mut last_refresh = now_ms();
    loop {
        app.step_spawns();
        if now_ms().saturating_sub(last_refresh) >= REFRESH_MS {
            app.refresh();
            app.record_status();
            last_refresh = now_ms();
        }
        if !pause(Duration::from_millis(READINESS_GAP_MS as u64)) {
            break;
        }
    }
}

/// The production pause, which never asks the loop to stop.
pub(crate) fn sleep(gap: Duration) -> bool {
    std::thread::sleep(gap);
    true
}
