//! The supervisor's half: decide which entries are due, spend the day, publish one job request.
//!
//! pmd never claims or launches what it publishes. A broker does that, exactly as it does for a
//! request an agent wrote. → `docs/decisions.md`, "pmd publishes a scheduled run as a spawn request".

use std::path::Path;

use sha2::{Digest, Sha256};

use super::{SchedulerState, Schedules, request_root, schedules_path, state_path};
use crate::clock::{Epoch, local_day_index};
use crate::schedule::{self, Due};
use crate::spawn::{self, SpawnArgs, SpawnRequest};

/// What one sweep did, for the caller to log. Counts rather than prose, so a test asserts on it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fired {
    /// Entries whose request was published.
    pub published: Vec<String>,
    /// Entries whose day closed with nobody running. The day is spent and nothing was sent.
    pub missed: Vec<String>,
    /// One line per entry that could not be published. The day is spent either way.
    pub problems: Vec<String>,
}

impl Fired {
    pub fn is_quiet(&self) -> bool {
        self.published.is_empty() && self.missed.is_empty() && self.problems.is_empty()
    }
}

/// Fire every entry that is due, and spend its day.
///
/// `now` and `offset_secs` come from the caller so this stays testable against a table rather than
/// a clock, the same way [`crate::schedule::due`] does.
pub fn keep_schedules(registry: &Path, now: Epoch, offset_secs: i64) -> Fired {
    let mut fired = Fired::default();
    let schedules: Schedules =
        match crate::state::read_json_opt::<Schedules>(&schedules_path(registry)) {
            Ok(Some(schedules)) => schedules,
            // NO FILE IS NO WORK, not an error: a fleet with no scheduled task never creates one.
            Ok(None) => return fired,
            Err(error) => {
                fired
                    .problems
                    .push(format!("the schedule list could not be read: {error}"));
                return fired;
            }
        };
    // THE LEASE MAKES THE LATCH HOLD ACROSS PROCESSES. One pmd owns one socket, so two can run on
    // one registry, and both would read the same unspent day and publish. Under this lock the
    // second reads the day the first already spent, and `schedule::due`'s high-water mark then
    // returns `Idle`. The lock is keyed by the state file's path alone, so every spelling of that
    // path names one lock. → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing
    // one makes no session".
    let state_file = state_path(registry);
    let _lease = match crate::lease::acquire_with_retry(
        &crate::lease::write_lock_path(&state_file),
        3,
        std::time::Duration::from_millis(25),
    ) {
        Ok(Some(lease)) => lease,
        // FAILS CLOSED. Another pmd is mid-decision, or the lock will not open; either way
        // publishing now is the one outcome that cannot be taken back.
        Ok(None) => return fired,
        Err(error) => {
            fired
                .problems
                .push(format!("the scheduler lock could not be opened: {error}"));
            return fired;
        }
    };
    let mut state: SchedulerState = match crate::state::read_json_opt::<SchedulerState>(&state_file)
    {
        Ok(Some(state)) => state,
        Ok(None) => SchedulerState::default(),
        Err(error) => {
            fired
                .problems
                .push(format!("the scheduler state could not be read: {error}"));
            return fired;
        }
    };

    let today = local_day_index(now, offset_secs);
    for entry in schedules.entries.iter().filter(|entry| entry.enabled) {
        let spent = state.fired_day.get(&entry.id).copied();
        let due = schedule::due(entry.at_sod, spent, now, offset_secs);
        if due == Due::Idle {
            continue;
        }
        // SPEND THE DAY AND PERSIST IT BEFORE PUBLISHING. A crash between the two loses ONE firing;
        // the other order republishes on every 500ms sweep until the write lands.
        state.fired_day.insert(entry.id.clone(), today);
        state.updated_at = now;
        if let Err(error) = crate::state::write_json_atomic(&state_file, &state) {
            fired.problems.push(format!(
                "{} was not started: its day could not be recorded ({error})",
                entry.id
            ));
            // Return rather than continue: the stamp is what stops a republish, so without it every
            // later entry in this loop would be at the same risk on the next sweep.
            return fired;
        }
        if due == Due::Missed {
            fired.missed.push(entry.id.clone());
            continue;
        }
        let request = SpawnRequest {
            schema_version: spawn::SCHEMA_VERSION,
            request_id: occurrence_id(&entry.id, today),
            // THE ENTRY IS THE PARENT, and it is not a session. Nothing resolves this id to a row,
            // which is the honest answer: a scheduled task has no agent waiting for its receipt, and
            // the broker's orphan path already answers a receipt whose parent is absent.
            parent_session: entry.id.clone(),
            created_at: now,
            args: SpawnArgs {
                message: entry.task.clone(),
                dir: Some(entry.folder.clone()),
                ..SpawnArgs::default()
            }
            .normalized(),
        };
        match spawn::publish_request(&spawn::requests_dir(&request_root(registry)), &request) {
            Ok(_) => fired.published.push(entry.id.clone()),
            // Recorded, not retried: the day is already spent, and the next sweep must not treat a
            // failed write as an unspent day.
            Err(error) => fired
                .problems
                .push(format!("{} could not be published: {error:#}", entry.id)),
        }
    }
    fired
}

/// The request id of one occurrence, derived so one (entry, day) can never name two children.
///
/// Derived rather than random because the broker's claim is keyed by it: a retried sweep that
/// minted a fresh id would stage a second child for a day already spent.
fn occurrence_id(entry_id: &str, day: i64) -> String {
    let digest = Sha256::digest(format!("schedule\0{entry_id}\0{day}"));
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    crate::job_engine::session::format_uuid_v4(bytes)
}
