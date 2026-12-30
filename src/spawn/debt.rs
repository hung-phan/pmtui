//! What a broker still OWES a session list, read from DURABLE state alone.
//!
//! Two processes need this answer and only one of them is a broker. `pmtui broker --drain` asks it
//! to know when it may stop; pmd asks it to know whether to start one at all. A second
//! implementation in pmd would be a second definition of "finished", so this is the only one.
//!
//! WHY NOT "THE DIRECTORY HAS A REQUEST": a request file outlives its answer by
//! [`RETENTION_SECS`], seven days. A daily task would therefore leave pmd starting a drain every
//! backoff window for a week after each run.
//! → `docs/decisions.md`, "a headless broker drains, and absence has to be proven".

use std::path::{Path, PathBuf};

use crate::registry::{LaunchKind, LaunchState, Registry, SpawnOutcome};
use crate::scheduler;
use crate::spawn::{self, Listed, ReceiptState};
use crate::state::ProjectPaths;

/// The scheduler's own `spawn-requests/`, which no row owns.
pub fn scheduler_request_dir(registry: &Path) -> PathBuf {
    spawn::requests_dir(&scheduler::request_root(registry))
}

/// Every `spawn-requests/` a broker of `reg` reads: one per row, then the scheduler's.
///
/// `ProjectPaths::for_session` MUST match `src/bin/pmtui/seed.rs`'s `entry_state_paths` and the
/// daemon's `entry_paths`, which is the same constraint those two already carry.
pub fn request_dirs(registry: &Path, reg: &Registry) -> Vec<PathBuf> {
    reg.projects
        .iter()
        .map(|row| spawn::requests_dir(&ProjectPaths::for_session(&row.root, &row.id).state_dir()))
        .chain([scheduler_request_dir(registry)])
        .collect()
}

/// Why a broker of `dirs` cannot call itself finished, or `None` when nothing is outstanding.
///
/// A FAILED READ IS NEVER AN ANSWER ABOUT ABSENCE, so an unreadable session list or an unlistable
/// requests directory is debt. `App::refresh` loads the registry with `unwrap_or_default`; read
/// that way a broker with ten running jobs looks finished.
pub fn outstanding_in(reg: &Registry, dirs: &[PathBuf]) -> Option<String> {
    for dir in dirs {
        for listed in spawn::list_requests(dir) {
            let id = match listed {
                Listed::Request(id) => id,
                // `list_requests` answers a directory it cannot list with one `Skipped`, which is
                // the only way to tell "nothing to do" from "I could not look".
                Listed::Skipped { name, reason } => {
                    return Some(format!("{name} could not be read: {reason}"));
                }
            };
            if let Some(why) = request_debt(dir, &id) {
                return Some(why);
            }
        }
    }
    // A row whose request file retention has already removed, which the loop above cannot see.
    harvest_candidate(reg).map(|id| format!("job {id} is still running"))
}

/// [`outstanding_in`] over every directory a broker of `registry` reads.
pub fn outstanding(registry: &Path) -> Option<String> {
    let reg = match Registry::load(registry) {
        Ok(reg) => reg,
        Err(error) => return Some(format!("the session list could not be read: {error}")),
    };
    outstanding_in(&reg, &request_dirs(registry, &reg))
}

/// Whether a broker still owes this ONE request something.
fn request_debt(dir: &Path, id: &str) -> Option<String> {
    let receipt = match spawn::read_receipt(dir, id) {
        Ok(receipt) => receipt,
        Err(error) => return Some(format!("receipt {id} could not be read: {error}")),
    };
    let Some(receipt) = receipt else {
        return Some(format!("request {id} has no receipt yet"));
    };
    let state = receipt.state;
    if !state.is_final() {
        return Some(format!("request {id} is {state:?}"));
    }
    // `Ready` IS NOT AN ENDING FOR A JOB. The receipt goes final when the child came up, and the
    // run is what happens next; a dashboard keeps watching such a row until the tmux session is
    // gone. For a CHAT child `Ready` is the whole of what a broker owed. `NeedsAttention` is
    // excluded for both, exactly as the harvest excludes it: that launch asked for a person, and a
    // broker that waits for one never releases the lease.
    let job = receipt.kind == LaunchKind::Job;
    let watching = matches!(state, ReceiptState::Ready | ReceiptState::OutcomeUnknown);
    (job && watching).then(|| format!("job {id} is {state:?}"))
}

/// A job the harvest would still act on, by the same test `retire_finished_jobs` uses.
fn harvest_candidate(reg: &Registry) -> Option<String> {
    reg.projects
        .iter()
        .find(|row| {
            row.launch.as_ref().is_some_and(|launch| {
                launch.kind == LaunchKind::Job
                    && launch.state == LaunchState::Started
                    && matches!(
                        launch.outcome,
                        Some(SpawnOutcome::Ready | SpawnOutcome::OutcomeUnknown)
                    )
            })
        })
        .map(|row| row.id.clone())
}
