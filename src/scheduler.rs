//! Daily tasks that belong to a FOLDER, not to a session.
//!
//! A scheduled task names a directory, a time of day and what to do. Nothing about it requires a
//! session to exist first, and firing one creates no session: pmd publishes a job request naming
//! the folder, a broker runs it, and the job reports and exits.
//!
//! The first design made a schedule an attribute of a session instead. The owner tested it and
//! rejected it: the tab became a roster of every session with an empty time column, and nothing
//! could be scheduled in a folder that had no session on Autopilot.
//! → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::clock::Epoch;

/// One scheduled task, as the human wrote it. pmtui is the only writer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleEntry {
    /// Stable across edits, so pmd's spent-day latch survives a retimed entry.
    pub id: String,
    pub folder: PathBuf,
    /// Seconds after midnight, `0..86_400`, IN THE ZONE [`ScheduleEntry::tz_offset_secs`] names.
    pub at_sod: u32,
    /// Seconds EAST OF UTC that [`ScheduleEntry::at_sod`] is a wall-clock time in.
    ///
    /// WITHOUT IT A TIME MEANT WHATEVER THE OWNING MACHINE MEANT BY IT. The dashboard drew a bare
    /// `09:00` for a row on a UTC host beside a `09:00` on a laptop seven hours east, in one
    /// column, and the form sent a typed time as typed — so a person asking for their own morning
    /// got the far machine's. The pair `(at_sod, tz_offset_secs)` is a wall-clock rule that
    /// converts to an instant on demand; any viewer can render it in any zone.
    ///
    /// `None` MEANS THE OWNING MACHINE'S CURRENT OFFSET, which is exactly what every entry written
    /// before this field meant, so an existing schedules file keeps firing at the same moment.
    ///
    /// shortcut: a FIXED offset, chosen over a zone name — so an entry in a zone that observes DST
    /// fires an hour out after a transition until it is re-saved. Correct all year for UTC and for
    /// any zone with no transitions. Upgrade to an IANA zone name, resolved per day, if a daily
    /// task ever matters to the minute across one.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_secs: Option<i64>,
    /// The job's prompt.
    pub task: String,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

fn enabled_by_default() -> bool {
    true
}

/// What a task may be, in bytes. Matches the goal budget in `advise`, because a task is the same
/// kind of prose: it becomes the job's prompt.
pub const MAX_TASK_BYTES: usize = 4 * 1024;

/// Why this task cannot be saved, if it cannot.
///
/// EVERY WRITER CALLS THIS, because the next gate down is too late to be an answer: an over-long
/// task saved happily, pmd latched the day as spent, and only then did the broker refuse the
/// request file for being over `spawn::MAX_REQUEST_BYTES` — so the occurrence was gone and the
/// human had no refusal to read.
/// → `docs/decisions.md`, "composing a scheduled task must not rewrite the task".
pub fn task_refusal(task: &str) -> Option<String> {
    let len = task.len();
    (len > MAX_TASK_BYTES)
        .then(|| format!("the task is {len} bytes, over the {MAX_TASK_BYTES} cap"))
}

/// HOW MANY DELETED ENTRY IDS ARE REMEMBERED. The window this guards is the gap between a create
/// being dispatched and landing, so it is bounded by ssh rather than by days: a few dozen deletes
/// would have to intervene to evict an id that is still in flight.
///
/// shortcut: a COUNT, not a clock. A timestamp per id would need a retention sweep and a second
/// schema field for a hazard that lives for seconds. Upgrade it if a fleet ever deletes tasks fast
/// enough to evict a live one, which would need 64 deletions inside one ssh round trip.
pub const REMEMBERED_DELETIONS: usize = 64;

/// THE INTENT FILE, pmtui's to write. Its shape is a struct rather than a bare array so a later
/// field does not need a migration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedules {
    #[serde(default)]
    pub entries: Vec<ScheduleEntry>,
    /// The ids a DELETE removed, oldest first — the tombstone a create checks.
    ///
    /// AN ENTRY CANNOT BE ITS OWN REPLAY RECORD once it is gone. `--create` dedupes a retried
    /// create by finding its own first attempt, which works only while that attempt EXISTS: after a
    /// delete, a delayed duplicate took the `None` arm and recreated a task the human had removed,
    /// and it then FIRED. Reproduced by `pmtui-codex`.
    /// → `docs/decisions.md`, "a deleted task stays deleted, because an entry cannot be its own
    /// replay record".
    #[serde(default)]
    pub deleted: Vec<String>,
}

impl Schedules {
    /// Record that `id` was deleted, keeping the newest [`REMEMBERED_DELETIONS`].
    ///
    /// Moves an id already present to the newest end rather than keeping two, so repeating a
    /// delete cannot evict the rest of the record with copies of one id.
    pub fn remember_deletion(&mut self, id: String) {
        self.deleted.retain(|seen| *seen != id);
        self.deleted.push(id);
        let over = self.deleted.len().saturating_sub(REMEMBERED_DELETIONS);
        self.deleted.drain(..over);
    }
}

/// THE RUNTIME FILE, pmd's to write: the local day each entry last SPENT.
///
/// Separate from [`Schedules`] because they have different writers, which is the same split
/// `config.json` and `state.json` keep for a session.
/// → `docs/DESIGN.md`, "Ownership and writes".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerState {
    /// Entry id -> the local day index it last processed. A day at or before this is spent.
    #[serde(default)]
    pub fired_day: BTreeMap<String, i64>,
    #[serde(default)]
    pub updated_at: Epoch,
}

/// `<registry>.schedules.json` — beside the registry, because the entries belong to the fleet that
/// registry describes and not to any project in it.
pub fn schedules_path(registry: &Path) -> PathBuf {
    sibling(registry, ".schedules.json")
}

/// `<registry>.scheduler-state.json`.
pub fn state_path(registry: &Path) -> PathBuf {
    sibling(registry, ".scheduler-state.json")
}

/// The state directory a scheduled task's requests live under, so
/// [`crate::spawn::requests_dir`] and the receipt helpers work unchanged for an entry that has no
/// project row to hang them on.
pub fn request_root(registry: &Path) -> PathBuf {
    sibling(registry, ".scheduler")
}

/// `pm-sched-<hash of the registry path>` — THE TMUX SERVER A SCHEDULED JOB RUNS ON, which pmtui
/// owns and no human attaches to.
///
/// NOT THE AGENT SERVER, and that is the whole reason this exists. A scheduled task has no parent
/// terminal, so its pane is the only thing on its server and the server exits with it — leaving
/// nothing to answer `observe_server` and no `ThisLaunchIsGone` to authorise retiring the row. The
/// answer is `exit-empty off` ([`crate::tmux::Driver::keep_server_answering`]), which is a
/// SERVER-WIDE option: setting it on the agent server would silently change the lifetime of a server
/// a human attaches panes to. So the jobs get a server of their own.
/// → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done signal is
/// not evidence".
///
/// Keyed by the registry path, like [`request_root`] and
/// [`crate::lease::spawn_broker_lock_path`], so a second registry is a second server and two fleets
/// cannot see each other's panes. Hashed rather than suffixed because `tmux -L` takes a NAME, not a
/// path.
pub fn job_socket(registry: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;

    format!(
        "pm-sched-{:016x}",
        crate::lease::fnv64(registry.as_os_str().as_bytes())
    )
}

/// Suffixed rather than joined, so the path is derived the same way
/// [`crate::lease::spawn_broker_lock_path`] derives the broker lock and a registry in any directory
/// keeps its scheduler files next to it.
fn sibling(registry: &Path, suffix: &str) -> PathBuf {
    let mut name = registry.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// The folders of every entry that is ON.
///
/// THE SUPERVISOR'S REASON TO RUN, which is all this is used for now: `App::ensure_daemon_for_
/// enabled_autopilot` counts it, because pmd is the only thing that fires an entry and an entry has
/// no registry row to be counted by. The broker does NOT use this: a scheduled request is checked
/// against the ONE entry that asked for it, by id, in `app/spawning.rs`'s `schedule_refusal`. A
/// union of folders let a request borrow the folder of a different enabled entry.
/// → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
pub fn allowed_folders(registry: &Path) -> Vec<PathBuf> {
    crate::state::read_json_opt::<Schedules>(&schedules_path(registry))
        .ok()
        .flatten()
        .map(|schedules| {
            schedules
                .entries
                .into_iter()
                // A DISABLED ENTRY AUTHORISES NOTHING. Turning one off is how a human withdraws
                // permission for that folder, and a request already on disk must not outlive it.
                .filter(|entry| entry.enabled)
                .map(|entry| entry.folder)
                .collect()
        })
        .unwrap_or_default()
}

pub mod fire;

#[cfg(test)]
mod tests;
