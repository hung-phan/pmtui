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

/// Whether `pid` still names a process, used ONLY to ignore an abandoned yield request.
///
/// See the call site for why a wrong answer here is harmless in both directions.
fn requester_still_running(pid: u32) -> bool {
    std::path::Path::new("/proc").join(pid.to_string()).exists()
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
                    // AND THE REQUESTER IS STILL THERE. Age alone let an ABANDONED marker move an
                    // unrelated later broker: `pmtui-codex` started two fresh `--drain` brokers
                    // after both requesters had exited and BOTH printed `broker stopped:
                    // HandedOver` with the receipt still `Ready`. A dashboard clears its own
                    // request on acquiring, so a surviving one usually means a crash — and once
                    // `session --remove` writes these too, a request outliving its short-lived CLI
                    // process is the ordinary case rather than the rare one.
                    //
                    // A HINT, NOT EVIDENCE: a pid this process cannot see reads as gone, which only
                    // means the marker is ignored and the asker retries. Nothing is destroyed
                    // either way, which is the only reason reading `/proc` is acceptable at all.
                    // → `docs/decisions.md`, "proc is a hint about this process, never evidence
                    // about another".
                    && requester_still_running(request.requested_by_pid)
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
