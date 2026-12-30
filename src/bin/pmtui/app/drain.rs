//! Whether this broker may stop: the durable debt plus the phases it holds in memory.
//!
//! `pmtui broker --drain` exists because the lease is held for a process life
//! (`app/spawning.rs`), so a broker that never exits blocks a later dashboard's `d`. Stopping is
//! only safe once nothing is outstanding, and a claim precedes every side effect — so an exit
//! between the claim and the launch loses the run.
//! → `docs/decisions.md`, "a headless broker drains, and absence has to be proven".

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
