//! Whether this broker may stop: the durable debt plus the phases it holds in memory.
//!
//! `pmtui broker --drain` exists because the lease is held for a process life
//! (`app/spawning.rs`), so a broker that never exits blocks a later dashboard's `d`. Stopping is
//! only safe once nothing is outstanding, and a claim precedes every side effect — so an exit
//! between the claim and the launch loses the run.
//! → `docs/decisions.md`, "a headless broker drains, and absence has to be proven".

use agent_manager::clock::{Clock as _, SystemClock};
use agent_manager::lease;

use super::App;

/// Whether a broker may stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Debt {
    /// Nothing is outstanding, and every read this answer rests on SUCCEEDED.
    Settled,
    /// Work remains, or a read failed — so absence was never established. The string says which,
    /// for the status a headless run leaves behind.
    Owed(String),
}

impl Debt {
    pub(crate) fn why(&self) -> Option<&str> {
        match self {
            Debt::Settled => None,
            Debt::Owed(why) => Some(why),
        }
    }
}

impl App {
    /// What this broker still owes.
    ///
    /// The durable half is [`spawn::debt::outstanding`], which pmd asks the same question with.
    /// The two checks here cannot be durable: a request mid-phase and a cancel awaiting its grace
    /// live in this process, and a broker that exited would have them rediscovered by the next
    /// one's startup pass rather than carried across.
    pub(crate) fn broker_debt(&self) -> Debt {
        if !self.spawn.jobs.is_empty() {
            let n = self.spawn.jobs.len();
            return Debt::Owed(format!("{n} request(s) are mid-phase"));
        }
        if !self.spawn.asked_to_stop.is_empty() {
            let n = self.spawn.asked_to_stop.len();
            return Debt::Owed(format!("{n} job(s) were asked to stop"));
        }
        match agent_manager::spawn::debt::outstanding(&self.registry_path) {
            Some(why) => Debt::Owed(why),
            None => Debt::Settled,
        }
    }
}

/// A dashboard's standing request that the broker lease be released.
///
/// Only the PID and the time, because the point is liveness rather than identity: the requester
/// clears it the moment it acquires, and a request older than [`YIELD_GRACE_SECS`] is ignored, so
/// a dashboard that died mid-request cannot stop every later drain for ever.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct YieldRequest {
    requested_by_pid: u32,
    requested_at: agent_manager::clock::Epoch,
}

/// How long a yield request is honoured. A drain finishes its current frame and exits, which is
/// seconds; this is the window in which a CRASHED requester stops being believed.
const YIELD_GRACE_SECS: i64 = 60;

/// Ask whoever holds the broker lease to let go, without an `App`.
///
/// `pmtui session --remove` has no dashboard and no broker loop, so it had no way to ask — it
/// refused a job row outright and TOLD THE HUMAN TO STOP THE HOLDER. That instruction is what made
/// a live fleet lose its broker: the holder was already willing to hand over, and the only thing
/// missing was the request.
/// → `docs/decisions.md`, "a refusal that says stop a process must have tried asking it first".
pub(crate) fn ask_for_the_broker_lease_at(registry: &std::path::Path) -> anyhow::Result<()> {
    let request = YieldRequest {
        requested_by_pid: std::process::id(),
        requested_at: SystemClock.now(),
    };
    agent_manager::state::write_json_atomic(&lease::broker_yield_path(registry), &request)
}

/// Drop a yield request made by THIS process, whatever came of it.
///
/// A marker is only ever honoured while its asker is waiting, so one must not outlive the process
/// that wrote it: an abandoned request moved unrelated later brokers, which `pmtui-codex` measured
/// as two fresh drains both handing over with nothing waiting for the lease.
///
/// TWO LIMITS IT DOES NOT CLOSE, both reproduced by `pmtui-codex` on real processes and both
/// retained deliberately — neither lost a job:
///
/// 1. ONE MARKER PER REGISTRY, so two waiters share it. A published and paused; B overwrote the
///    marker, timed out and cleared it; A was still alive and waiting, spent a further 3805ms
///    retrying and returned 3 while a willing drain held the lease. Whoever gives up first clears
///    the request for everyone. The read-then-unlink pair below can likewise remove a DIFFERENT
///    writer's fresh marker if it lands between the two calls.
/// 2. `SIGKILL` SKIPS THIS, so a killed waiter's marker persists until the 60s age bound. Both a
///    resumed holder and a fresh drain then hand over with nothing waiting. Once a holder has
///    decided to yield, clearing cannot undo the decision, so the cost is one unnecessary handover.
///
/// The fix for both, when it is worth making, is NOT a liveness guess — that was tried and
/// regressed. It is one persistent per-registry waiter lockfile: each waiter holds a SHARED `flock`
/// for as long as it waits, and the drain probes with a non-blocking EXCLUSIVE lock, which fails
/// exactly while at least one waiter lives. That covers overlapping waiters and crashes alike,
/// needs no `/proc` and no read-then-unlink, and works where `/proc` does not. `pmtui-codex`
/// proposed it; `rustix::fs::FlockOperation` already has the primitive. It needs the DASHBOARD to
/// hold its lock across frames, which is why it is a change of its own rather than a third revision
/// of this one. → `docs/review-backlog.md`.
pub(crate) fn stop_asking_at(registry: &std::path::Path) {
    let path = lease::broker_yield_path(registry);
    let ours = agent_manager::state::read_json_opt::<YieldRequest>(&path)
        .ok()
        .flatten()
        .is_some_and(|request| request.requested_by_pid == std::process::id());
    if ours {
        let _ = std::fs::remove_file(&path);
    }
}

impl App {
    /// Ask whoever holds the broker lease to let go.
    ///
    /// Written by a DASHBOARD only. A headless broker that loses the race must not write one, or
    /// two drains would take turns asking each other to leave and neither would do the work.
    pub(crate) fn ask_for_the_broker_lease(&mut self) {
        if self.dashboard_owner_nonce.is_none() {
            return;
        }
        if let Err(error) = ask_for_the_broker_lease_at(&self.registry_path) {
            self.note_once(
                "broker-yield:write".into(),
                format!("spawn: could not ask the broker to hand over ({error:#})"),
            );
        }
    }

    /// Whether a live dashboard is waiting for this broker's lease.
    pub(crate) fn asked_to_hand_over(&self) -> bool {
        let path = lease::broker_yield_path(&self.registry_path);
        agent_manager::state::read_json_opt::<YieldRequest>(&path)
            .ok()
            .flatten()
            .is_some_and(|request| {
                request.requested_by_pid != std::process::id()
                    && SystemClock.now() - request.requested_at <= YIELD_GRACE_SECS
                // NO LIVENESS TEST HERE, and the attempt to add one was a REGRESSION. I argued
                // a `/proc` read was a safe hint because a wrong answer only makes the asker
                // retry. `pmtui-codex` measured that there is no asker left to retry: a CLI
                // publishes its request and EXITS before the broker next samples, so four real
                // removals 650ms apart all returned 3 while the holder kept its lease. And on a
                // host with no `/proc` — macOS — not even a persistent dashboard could ever
                // satisfy it, so handover stopped existing. A predicate with no progress
                // guarantee is not a hint.
                //
                // The abandoned-marker problem it was meant to answer is solved where it
                // belongs: the asker now stays alive to acquire and REMOVES its own request
                // either way, so a marker does not outlive its process in the first place.
                // → `docs/decisions.md`, "the asker waits, rather than the holder guessing who
                // asked".
            })
    }

    /// Drop a request this process made, once it no longer needs one. Called when the lease is
    /// taken and when the dashboard stops.
    pub(crate) fn stop_asking_for_the_broker_lease(&self) {
        let path = lease::broker_yield_path(&self.registry_path);
        let ours = agent_manager::state::read_json_opt::<YieldRequest>(&path)
            .ok()
            .flatten()
            .is_some_and(|request| request.requested_by_pid == std::process::id());
        if ours {
            let _ = std::fs::remove_file(&path);
        }
    }
}
