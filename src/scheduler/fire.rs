//! The supervisor's half: decide which entries are due, spend the day, publish one job request.
//!
//! pmd never claims or launches what it publishes. A broker does that, exactly as it does for a
//! request an agent wrote. → `docs/decisions.md`, "pmd publishes a scheduled run as a spawn request".

use std::path::Path;

use sha2::{Digest, Sha256};

use super::{SchedulerState, Schedules, request_root, schedules_path, state_path};
use crate::clock::Epoch;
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
    /// How many entries are ON, counted before any lock or latch.
    ///
    /// THE SUPERVISOR'S REASON TO STAY. pmd decides whether to keep running from session ROWS
    /// (`daemon::row::entry_needs_pmd`), and an entry is not a row, so a fleet of scheduled tasks
    /// and nothing else exited at the idle boundary and never fired again. Measured by
    /// `pmtui-codex` across three real pmd instances through the 300s boundary.
    /// → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
    pub watching: usize,
}

impl Fired {
    pub fn is_quiet(&self) -> bool {
        self.published.is_empty() && self.missed.is_empty() && self.problems.is_empty()
    }

    /// Whether the supervisor must stay running for these entries.
    pub fn keeps_the_daemon(&self) -> bool {
        self.watching > 0
    }
}

/// Fire every entry that is due, and spend its day.
///
/// `now` and `offset_secs` come from the caller so this stays testable against a table rather than
/// a clock, the same way [`crate::schedule::due`] does.
pub fn keep_schedules(registry: &Path, now: Epoch, offset_secs: i64) -> Fired {
    let mut fired = Fired::default();
    // THIS READ IS THE COMMIT POINT. An edit saved after it still publishes the task text this sweep
    // read, deliberately: a save is not live revocation of a sweep already in flight. Re-reading
    // under the state lock below would only NARROW the window, never close it, because pmtui saves
    // under the schedules file's own write lock and not this one. `pmtui-codex` measured the window
    // by saving new text between this read and the lock, and got one publication of the old text.
    // What IS live is the folder: the broker re-checks that an enabled entry names it.
    // → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
    let schedules: Schedules =
        match crate::state::read_json_opt::<Schedules>(&schedules_path(registry)) {
            Ok(Some(schedules)) => schedules,
            // NO FILE IS NO WORK, not an error: a fleet with no scheduled task never creates one.
            Ok(None) => return fired,
            // `{error:#}` prints the whole chain; a plain `{error}` showed only `parse <path>` and
            // dropped serde's reason, which is the one fact a person needs.
            Err(error) => {
                fired.problems.push(format!(
                    "the schedule list could not be read: {error:#}.{}",
                    crate::scheduler::stale_code_hint()
                ));
                return fired;
            }
        };
    // COUNTED BEFORE THE LOCK, because the count is pmd's reason to stay running and a sweep that
    // loses the race still has that reason. Exiting because another pmd held the lock is how a
    // fleet loses its supervisor.
    fired.watching = schedules
        .entries
        .iter()
        .filter(|entry| entry.enabled)
        .count();

    // THE LEASE MAKES THE LATCH HOLD ACROSS PROCESSES. One pmd owns one socket, so two can run on
    // one registry, and both would read the same unspent day and publish. Under this lock the
    // second reads the day the first already spent, and `schedule::due`'s high-water mark then
    // returns `Idle`. The lock is keyed by the state file's path alone, and `state_path` resolves
    // the registry's real spelling, which is what makes "every spelling names one lock" true — this
    // comment asserted it while the derivation still used the literal path.
    // → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no
    // session", and "a derived path is only as unique as the spelling it came from".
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
            fired.problems.push(format!(
                "the scheduler state could not be read: {error:#}.{}",
                crate::scheduler::stale_code_hint()
            ));
            return fired;
        }
    };

    for entry in schedules.entries.iter().filter(|entry| entry.enabled) {
        // THE ENTRY'S OWN ZONE, falling back to this machine's for an entry written before the
        // field existed — which is what such an entry has always meant. Per entry rather than once
        // above the loop, because the zone decides which day-of-week and day-of-month an instant
        // falls on, so two entries seven hours apart can match different date fields at one instant.
        // → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
        let zone = entry.tz_offset_secs.unwrap_or(offset_secs);
        // AN UNREADABLE EXPRESSION IS SKIPPED IN SILENCE, deliberately. Every write path calls
        // `scheduler::cron_refusal`, so one can only arrive here by a hand-edit of the file — and
        // this loop runs twice a second, so reporting it would print forever rather than once. The
        // dashboard draws the expression, which is where a hand-edit is visible.
        let Ok(cron) = crate::schedule::cron::parse(&entry.cron) else {
            continue;
        };
        // RESOLVED IN THE ENTRY'S ZONE, because a legacy day index means nothing without one.
        let spent = state.spent_before(&entry.id, zone);
        let due = schedule::due(&cron, spent, now, zone);
        let Some(occurrence) = due.occurrence() else {
            continue;
        };
        // SPEND THE OCCURRENCE AND PERSIST IT BEFORE PUBLISHING. A crash between the two loses ONE
        // firing; the other order republishes on every 500ms sweep until the write lands.
        state.spend(&entry.id, occurrence, zone, now);
        if let Err(error) = crate::state::write_json_atomic(&state_file, &state) {
            fired.problems.push(format!(
                "{} was not started: its occurrence could not be recorded ({error})",
                entry.id
            ));
            // Return rather than continue: the stamp is what stops a republish, so without it every
            // later entry in this loop would be at the same risk on the next sweep.
            return fired;
        }
        if matches!(due, Due::Missed(_)) {
            // A TASK CANNOT MISS AN OCCURRENCE FROM BEFORE IT WAS WATCHED. An entry with no latch
            // has no history, and its latest occurrence is almost always in the past — so reporting
            // it would make a fresh pmd, or a newly created task, announce a missed window for
            // every entry it has just picked up. The occurrence is still SPENT above, which is what
            // stops it firing hours late; only the report is withheld.
            if spent.is_some() {
                fired.missed.push(entry.id.clone());
            }
            continue;
        }
        let request = SpawnRequest {
            schema_version: spawn::SCHEMA_VERSION,
            request_id: occurrence_id(&entry.id, occurrence),
            // THE ENTRY IS THE PARENT, and it is not a session. Nothing resolves this id to a row,
            // which is the honest answer: a scheduled task has no agent waiting for its receipt. The
            // broker reads an EMPTY parent as "scheduled" and answers the receipt in the scheduler's
            // own directory; it did not cover that case until this arm was built, so do not read the
            // orphan sweep as having handled it all along.
            parent_session: entry.id.clone(),
            created_at: now,
            args: SpawnArgs {
                message: entry.task.clone(),
                dir: Some(entry.folder.clone()),
                // ABSENT STAYS ABSENT, so an entry that names neither still gets the default the
                // spawn layer resolves from the dashboard — which is what it got before the fields
                // existed.
                agent: entry.agent,
                model: entry.model.clone(),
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

/// The request id of one occurrence, derived so one (entry, occurrence) can never name two children.
///
/// Derived rather than random because the broker's claim is keyed by it: a retried sweep that minted
/// a fresh id would stage a second child for an occurrence already spent.
///
/// KEYED ON THE INSTANT, NOT THE DAY. A day was sufficient only while an entry fired once a day; on
/// `*/10 * * * *` it is wrong 143 times in 144, because all six of an hour's requests hash alike and
/// the broker's claim folds them into one child — so the entry would fire once a day, in silence.
/// → `docs/decisions.md`, "a scheduled occurrence is keyed by its instant, not by its day".
pub(super) fn occurrence_id(entry_id: &str, occurrence: Epoch) -> String {
    let digest = Sha256::digest(format!("schedule\0{entry_id}\0{occurrence}"));
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    crate::job_engine::session::format_uuid_v4(bytes)
}
