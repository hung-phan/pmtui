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
    /// Seconds after local midnight, `0..86_400`.
    pub at_sod: u32,
    /// The job's prompt.
    pub task: String,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

fn enabled_by_default() -> bool {
    true
}

/// THE INTENT FILE, pmtui's to write. Its shape is a struct rather than a bare array so a later
/// field does not need a migration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedules {
    #[serde(default)]
    pub entries: Vec<ScheduleEntry>,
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

/// Suffixed rather than joined, so the path is derived the same way
/// [`crate::lease::spawn_broker_lock_path`] derives the broker lock and a registry in any directory
/// keeps its scheduler files next to it.
fn sibling(registry: &Path, suffix: &str) -> PathBuf {
    let mut name = registry.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

pub mod fire;

#[cfg(test)]
mod tests;
