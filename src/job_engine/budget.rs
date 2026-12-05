//! The two bounded-runtime budgets: wake count and wall clock. Both live here because
//! tuning one without seeing the other is how one silently shortened the other. The third
//! bound — the continuous-Busy stall — sits in [`super::drive`].

use anyhow::Result;

use crate::clock::Epoch;
use crate::job::AgentLoopState;

use super::{JobScheduler, JobTick};

/// Wakes without a human touch before the loop ESCALATES rather than re-invoking; `0`
/// disables, and a human answer refreshes the window. Sized so [`DEFAULT_MAX_WALL_CLOCK_S`]
/// is the budget that actually binds at every cadence from [`crate::job_engine::CADENCE_MIN_S`]
/// up — this one is only a backstop against a pathological wake storm. (Raised from 200,
/// which at the 60s cadence floor was 3h20m, so watching a session closely shortened how long
/// it could run.)
pub const DEFAULT_MAX_WAKES: u64 = 2000;
/// Default bounded wall-clock budget (24h): the wall-clock twin of [`DEFAULT_MAX_WAKES`].
/// Once a session's window (opened by the first tick that DRIVES the live session after a
/// reset — see [`JobScheduler::budget_backstop`]) exceeds this, the loop ESCALATES rather
/// than driving forever. A human answer refreshes the window; `0` disables the budget.
pub const DEFAULT_MAX_WALL_CLOCK_S: u64 = 86_400;

impl JobScheduler {
    /// Opens the wall-clock window on the FIRST tick that does real work on a live session,
    /// and spends it: once `now - window_start >= max_wall_clock_s` it ESCALATES via
    /// [`JobScheduler::park_stuck`] (never terminates). `Some(tick)` means spent. A human
    /// answer resets both budgets in [`JobScheduler::on_blocked`].
    ///
    /// The window must open on ANY driven tick rather than on a successful `send_keys`, or a
    /// session that is driven but never NUDGED has no bound at all — the marker paths return
    /// before any send, and a `state: "monitoring"` marker loop additionally CLEARS
    /// `busy_since`, disarming the stall backstop too. `wakes` is deliberately NOT bumped
    /// here and its budget stays in [`JobScheduler::nudge`]: a wake IS a delivered nudge, and
    /// counting driven ticks would let the 500ms sweep burn [`DEFAULT_MAX_WAKES`] in under two
    /// minutes.
    pub(super) fn budget_backstop(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
    ) -> Result<Option<JobTick>> {
        let start = *self.window_start.get_or_insert(now);
        if self.max_wall_clock_s > 0 && now - start >= self.max_wall_clock_s as i64 {
            let hours = self.max_wall_clock_s / 3600;
            let reason = format!(
                "agent-loop session still running after {hours} hours without being closed — \
                 close it, or answer to keep it going"
            );
            return Ok(Some(self.park_stuck(now, base, reason)?));
        }
        Ok(None)
    }
}
