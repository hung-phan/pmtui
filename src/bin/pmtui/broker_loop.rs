//! The frame loop of `pmtui broker`: the spawn broker's two rates with nothing drawn.

use std::time::Duration;

use crate::app::App;
use crate::app::spawning::READINESS_GAP_MS;
use crate::event_dispatch::REFRESH_MS;

/// How long a draining broker waits before trying a replacement that would not exec AGAIN.
///
/// The check itself is ONE metadata lookup and runs EVERY frame; only a FAILED exec backs off, because
/// `refresh_or_log` writes two lines per attempt and a per-frame retry buries `pmd.log`.
/// `pmtui-codex` measured 18 attempts, and so 36 lines, in one failed-exec drain.
///
/// Matched to pmd's own drain backoff rather than invented, and deliberately not longer: the same
/// inode has to be retried so a missing exec bit someone fixes is picked up.
const FAILED_REFRESH_BACKOFF_MS: u128 = 60_000;

/// When a draining broker may look for a new build again.
///
/// UNCHANGED MEANS THE NEXT FRAME, not the next refresh. The first version of this delayed the
/// cheap case by `REFRESH_MS` on the grounds that it "keeps the frame cadence" — which it does not:
/// phases advance at `READINESS_GAP_MS`, five times faster. `pmtui-codex` measured the hole that
/// left, replacing the executable while `Claimed` and polling the receipt against
/// `/proc/PID/exe`: `Staged` at +120ms and `Launching` at +440ms both ran on the OLD inode, with
/// the new image only at +631ms. That is exactly the stale-code staging the check was moved to the
/// top of the frame to prevent, reintroduced by the delay meant to quieten it.
///
/// So the delay applies ONLY to a failure. Two stats a frame is the price of the guarantee.
///
/// Split out because it is the only part of this a test can reach: whether the exec FAILED depends
/// on this process's own binary being replaced, which a test runner cannot do to itself.
/// → `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
pub(crate) fn next_refresh_attempt_after(now: u128, exec_failed: bool) -> u128 {
    match exec_failed {
        true => now + FAILED_REFRESH_BACKOFF_MS,
        false => now,
    }
}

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
/// A DRAINING BROKER BECOMES THE NEW BUILD, at the top of a frame.
///
/// This said "a broker must not self-exec and drop its lease", and that was reasoning rather than
/// evidence. The decision it leaned on rejects a holder EXITING mid-phase — see
/// `docs/decisions.md`, "a process that predates its file should say so", alternative (3) — which is
/// a different act from exec'ing at a boundary. `pmtui-codex` measured the real thing: a `--drain`
/// with one waiting scheduled job, its binary atomically replaced at `Ready`, kept its PID, mapped
/// the new inode, ran the engine job's argv exactly ONCE, wrote `Done`, and exited normally.
///
/// THE TOP OF THE FRAME, NOT AFTER `refresh`. After the refresh is later than necessary and leaves
/// a whole pass of old-code work in front of it: `step_spawns` advances staging, where a schema
/// read error can become a FINAL refusal, and a launch rechecks the schedule. The top of the next
/// frame is already between synchronous operations, so it is the earliest safe point rather than
/// the latest. It cannot undo an old refusal already written, and it does not make the upgrade
/// atomic with a frame — it only shortens the exposure.
///
/// DRAINING ONLY. A broker without `--drain` is a human's own process that keeps its lease on
/// purpose, and re-exec'ing it would be a surprise rather than a service.
///
/// The lease does not survive the exec, and that is measured too: without a contender the new image
/// takes it straight back; in a controlled gap another process took it and the new image then found
/// it held, which is the ordinary `Contended` exit. A replacement that cannot be exec'd returns an
/// error with the OLD image still holding the lease and still working.
/// → `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
pub(crate) fn run(
    app: &mut App,
    now_ms: &dyn Fn() -> u128,
    drain: bool,
    pause: &mut dyn FnMut(Duration) -> bool,
) -> Stopped {
    let mut last_refresh = now_ms();
    // Resolved ONCE, like pmd's: the question is "is the file at my path still the one I am", so a
    // baseline taken later would compare the new build against itself.
    let exe = agent_manager::selfexec::current_exe();
    let build = agent_manager::selfexec::identity(&exe);
    let mut next_refresh_attempt = 0u128;
    loop {
        if drain && now_ms() >= next_refresh_attempt {
            // SPLIT, so a replacement that cannot be exec'd is not retried every frame.
            // `refresh_or_log` returns ONLY on failure — a success replaces this image — and it logs
            // two lines each time, which at the frame rate is a flood: `pmtui-codex` measured 18
            // failed attempts and 36 lines in one failed-exec drain, landing in `pmd.log` for a
            // broker. Asking `replaced` first tells the two cases apart, so the cheap recheck keeps
            // the frame cadence and only a FAILURE backs off.
            //
            // THE SAME INODE IS RETRIED after the backoff, deliberately: a replacement that arrived
            // without its exec bit becomes runnable the moment somebody fixes it, and refusing to
            // look again would make that repair invisible.
            // → `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
            let exec_failed = agent_manager::selfexec::replaced(&exe, build);
            if exec_failed {
                agent_manager::selfexec::refresh_or_log(&exe, build, "broker");
            }
            next_refresh_attempt = next_refresh_attempt_after(now_ms(), exec_failed);
        }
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
