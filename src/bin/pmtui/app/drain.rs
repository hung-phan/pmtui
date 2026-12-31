//! Whether this broker may stop: the durable debt plus the phases it holds in memory.
//!
//! `pmtui broker --drain` exists because the lease is held for a process life
//! (`app/spawning.rs`), so a broker that never exits blocks a later dashboard's `d`. Stopping is
//! only safe once nothing is outstanding, and a claim precedes every side effect — so an exit
//! between the claim and the launch loses the run.
//! → `docs/decisions.md`, "a headless broker drains, and absence has to be proven".

use agent_manager::lease::{self, ProjectLease};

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

/// Join the processes waiting for the broker lease, holding a SHARED lock until the guard drops.
///
/// THE LOCK IS THE REQUEST, and it replaced a JSON marker that could not answer the holder's only
/// question. One marker per registry meant two waiters overwrote each other's and whichever gave up
/// first cleared it for both; a waiter killed with `SIGKILL` left one behind for a later unrelated
/// drain to honour; and a `/proc` check on the asker's pid, tried in between, REGRESSED — the asker
/// had already exited, and a host without `/proc` could then never hand over at all. All three were
/// measured by `pmtui-codex` on real processes.
///
/// `None` only means the holder's own exclusive probe held the file for the microseconds this
/// attempt landed in. THE CALLER MUST RETRY IT, inside whatever deadline it is already keeping —
/// this said "every caller is already in a retry loop" and the first one was not, which turned a
/// lost race into a refusal claiming a wait that never happened.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
pub(crate) fn join_the_waiters(
    registry: &std::path::Path,
) -> std::io::Result<Option<ProjectLease>> {
    lease::join_waiters(&lease::broker_waiters_path(registry))
}

impl App {
    /// Join the waiters for as long as this dashboard wants the broker lease.
    ///
    /// HELD ACROSS FRAMES, which is the whole point and the reason this is state rather than a call.
    /// `take_broker_role` asks once per frame, so a lock taken and dropped inside one frame would be
    /// invisible to a broker sampling between them. The guard lives in `spawn.waiting` until this
    /// dashboard either becomes the broker or stops wanting to be.
    ///
    /// A DASHBOARD ONLY. A headless broker that loses the race must not join, or two drains would
    /// take turns standing aside for each other and neither would do the work.
    pub(crate) fn ask_for_the_broker_lease(&mut self) {
        if self.dashboard_owner_nonce.is_none() || self.spawn.waiting.is_some() {
            return;
        }
        match join_the_waiters(&self.registry_path) {
            Ok(Some(held)) => self.spawn.waiting = Some(held),
            // A contended probe is not a failure: the next frame asks again.
            Ok(None) => {}
            Err(error) => self.note_once(
                "broker-waiters:join".into(),
                format!("spawn: could not join the waiters for the broker lease ({error})"),
            ),
        }
    }

    /// Whether anybody is waiting for this broker's lease RIGHT NOW.
    ///
    /// An exclusive non-blocking attempt fails exactly while a waiter holds its shared lock, which
    /// is what [`lease::is_held`] already does. An ERROR must not read as "somebody is waiting":
    /// keeping the lease is the conservative answer, and a probe that cannot run proves nothing.
    pub(crate) fn asked_to_hand_over(&mut self) -> bool {
        match lease::is_held(&lease::broker_waiters_path(&self.registry_path)) {
            Ok(answer) => answer.unwrap_or(false),
            // SAID ONCE, NOT SWALLOWED. Keeping the lease is still the answer — a probe that cannot
            // run proves nothing — but a holder that silently never hands over is indistinguishable
            // from one nobody asked, and `pmtui-codex` reached this arm with the waiters path as a
            // directory. `note_once` keys it so a persistent fault costs one line, not one a frame.
            Err(error) => {
                self.note_once(
                    "broker-waiters:probe".into(),
                    format!(
                        "spawn: could not check whether anybody is waiting for the broker lease \
                         ({error}); keeping it"
                    ),
                );
                false
            }
        }
    }

    /// Stop waiting, once this dashboard holds the lease or no longer wants it.
    ///
    /// Dropping the guard releases the shared lock. Nothing is deleted: the FILE is permanent and
    /// only the lock on it is transient, so there is no read-then-unlink pair that could remove a
    /// different waiter's claim.
    pub(crate) fn stop_asking_for_the_broker_lease(&mut self) {
        self.spawn.waiting = None;
    }

    /// Whether this dashboard holds no waiter lock — its OWN state, with no probe involved.
    ///
    /// A test asserting "it stopped waiting" wants this. The external `is_held` probe answers a
    /// different question that a sibling test's fork can hold open, which `pmtui-codex` reproduced.
    #[cfg(test)]
    pub(crate) fn spawn_is_not_waiting(&self) -> bool {
        self.spawn.waiting.is_none()
    }
}
