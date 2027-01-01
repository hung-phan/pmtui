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
#[serde(from = "Wire", into = "Wire")]
pub struct ScheduleEntry {
    /// Stable across edits, so pmd's spent-occurrence latch survives a retimed entry.
    pub id: String,
    pub folder: PathBuf,
    /// A 5-field cron expression, read in the zone [`ScheduleEntry::tz_offset_secs`] names.
    ///
    /// HELD AS TEXT, NOT AS A PARSED [`crate::schedule::cron::Cron`], so one unreadable entry
    /// refuses only itself. Parsing here would make a single hand-edited typo fail the whole file's
    /// deserialization and silence every other task in it. Every write path calls [`cron_refusal`]
    /// instead, which is where the human is.
    pub cron: String,
    /// Seconds EAST OF UTC that [`ScheduleEntry::cron`] is a wall-clock rule in.
    ///
    /// WITHOUT IT A TIME MEANT WHATEVER THE OWNING MACHINE MEANT BY IT. The dashboard drew a bare
    /// `09:00` for a row on a UTC host beside a `09:00` on a laptop seven hours east, in one
    /// column, and the form sent a typed time as typed — so a person asking for their own morning
    /// got the far machine's. The pair `(cron, tz_offset_secs)` is a wall-clock rule that converts
    /// to an instant on demand; any viewer can render it in any zone.
    ///
    /// IT DECIDES THE DATE FIELDS TOO, not only the hour. A wrong offset slid an `at_sod` fire by
    /// the offset error; it can move `0 0 * * mon` onto Sunday, because the zone is what says which
    /// day-of-week an instant falls on. So the field is load-bearing for all five fields.
    ///
    /// `None` MEANS THE OWNING MACHINE'S CURRENT OFFSET, which is exactly what every entry written
    /// before this field meant, so an existing schedules file keeps firing at the same moment.
    ///
    /// shortcut: a FIXED offset, chosen over a zone name — so an entry in a zone that observes DST
    /// fires an hour out after a transition until it is re-saved. Correct all year for UTC and for
    /// any zone with no transitions. It also makes local↔UTC a bijection, so no expression can name
    /// a wall-clock time the zone skips or repeats. Upgrade to an IANA zone name, resolved per day,
    /// if a task ever matters to the minute across a transition — and the first thing that upgrade
    /// gains is a refusal at the write for a time the zone does not have.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_secs: Option<i64>,
    /// The job's prompt.
    pub task: String,
    /// Which CLI the child runs. `None` means the default the spawn layer resolves, which is what
    /// every entry written before this field meant.
    ///
    /// OPTIONAL-WITH-DEFAULT, NOT REQUIRED, like every field added to this struct since: serde
    /// fails a `Vec<ScheduleEntry>` as a unit, so a field an older build must have makes one
    /// entry take the whole host's list down with it, while an unknown field is ignored.
    /// → `docs/decisions.md`, "an old build refuses the whole list, and that is the safe failure".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<crate::registry::Engine>,
    /// The child's model. `None` means the default; see [`ScheduleEntry::agent`] for the serde rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

impl ScheduleEntry {
    /// The `at_sod` a build that predates `cron` would read, when the rule has an honest one.
    ///
    /// SERIALIZED ALONGSIDE `cron`, so one registry can be shared with an older pmtui or pmd. A
    /// plain daily rule means exactly what `at_sod` meant, so both fields describe one intent and
    /// neither build is lied to. A rule naming anything else has NO such value and the field is
    /// omitted, because firing `*/15` once a day at some invented hour is worse than refusing it.
    ///
    /// THE OLDER BUILD THEN REFUSES THE WHOLE LIST, NOT THAT ENTRY. This comment claimed per-entry
    /// refusal and was wrong: `at_sod` is REQUIRED on a pre-cron build and serde fails a
    /// `Vec<Entry>` as a unit, so ONE entry without it makes every entry in that document or file
    /// unreadable. Measured against a real 0.5.2 dashboard reading a 0.5.7 host: adding
    /// `0 9-17/2 * * 1-5` beside a daily task made tab 3 draw NO far rows and say "its tasks are
    /// unknown"; removing only that task brought the daily row back.
    ///
    /// NOT WORKED AROUND, DELIBERATELY. Omitting the unreadable entries from what an old reader
    /// receives would make a host with two tasks report ONE AS THE WHOLE LIST, which `docs/SPEC.md`
    /// forbids in as many words: "A machine that cannot answer MUST NOT read as a machine with no
    /// tasks." An unreadable answer reported as unknown is the SAFE failure and the one already
    /// specified; a short list presented as complete is a lie about the fleet. There is no third
    /// option, because a pre-cron reader cannot be told "there are two and you may read one".
    /// → `docs/decisions.md`, "an old build refuses the whole list, and that is the safe failure".
    pub fn legacy_at_sod(&self) -> Option<u32> {
        crate::schedule::cron::parse(&self.cron)
            .ok()
            .and_then(|cron| cron.daily_sod())
    }
}

/// [`ScheduleEntry`] as it may appear ON DISK, so a file written before `cron` existed still loads.
///
/// A legacy `at_sod` IS a cron expression — `M H * * *` names exactly the same daily rule — so the
/// migration is lossless and needs no file rewrite. An entry carrying NEITHER field gets the empty
/// string, which fails [`cron_refusal`] and refuses only itself, rather than defaulting to a
/// midnight no one asked for.
#[derive(Serialize, Deserialize, Clone)]
struct Wire {
    id: String,
    folder: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cron: Option<String>,
    /// WRITTEN AS WELL AS READ, whenever the rule has an honest one. See
    /// [`ScheduleEntry::legacy_at_sod`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_sod: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tz_offset_secs: Option<i64>,
    task: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent: Option<crate::registry::Engine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default = "enabled_by_default")]
    enabled: bool,
}

impl From<ScheduleEntry> for Wire {
    fn from(entry: ScheduleEntry) -> Self {
        let at_sod = entry.legacy_at_sod();
        Self {
            id: entry.id,
            folder: entry.folder,
            cron: Some(entry.cron),
            at_sod,
            tz_offset_secs: entry.tz_offset_secs,
            task: entry.task,
            agent: entry.agent,
            model: entry.model,
            enabled: entry.enabled,
        }
    }
}

impl From<Wire> for ScheduleEntry {
    fn from(wire: Wire) -> Self {
        Self {
            id: wire.id,
            folder: wire.folder,
            cron: wire
                .cron
                .or_else(|| wire.at_sod.map(daily_at))
                .unwrap_or_default(),
            tz_offset_secs: wire.tz_offset_secs,
            task: wire.task,
            agent: wire.agent,
            model: wire.model,
            enabled: wire.enabled,
        }
    }
}

/// Seconds after midnight as the cron expression that fires at that time every day.
pub fn daily_at(at_sod: u32) -> String {
    let at_sod = at_sod.min(86_399);
    format!("{} {} * * *", (at_sod % 3_600) / 60, at_sod / 3_600)
}

fn enabled_by_default() -> bool {
    true
}

/// Why this expression cannot be saved, if it cannot.
///
/// EVERY WRITER CALLS THIS, for the reason [`task_refusal`] gives: the next gate down is pmd's fire
/// loop, which runs every 500ms and prints to stderr, so a refusal there would either spam twice a
/// second or say nothing at all. Here the human is still holding the form.
pub fn cron_refusal(expr: &str) -> Option<String> {
    crate::schedule::cron::parse(expr).err()
}

/// The expression a human's "when" text means: `HH:MM` is sugar for a daily time, and anything else
/// is read as the expression itself.
///
/// ONE FUNCTION FOR THE FORM AND THE CLI, so `--at 09:00`, `--cron "0 9 * * *"` and a typed `09:00`
/// cannot disagree about what was asked for.
///
/// WHITESPACE PICKS WHICH REFUSAL TO REPORT, because an expression always has five fields with gaps
/// between them while a time never has any. So `9am` and `0900` hear "is not a time; write it as
/// HH:MM" and `0 9 * *` hears which field is wrong — each gets the message about the thing it was
/// trying to be, instead of the other one's.
pub fn when_to_cron(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    if !typed.contains(char::is_whitespace) {
        return crate::schedule::parse_hhmm(typed).map(daily_at);
    }
    // THE TEXT AS TYPED, not `Cron`'s canonical form: `Display` expands `*/15` to `0,15,30,45`, and
    // a form that rewrote a human's expression on save would also make every `--expect` comparison
    // argue with the text they are looking at.
    crate::schedule::cron::parse(typed).map(|_| typed.to_string())
}

/// Where in its own day an entry first runs, for ordering one machine's list.
///
/// ONE DEFINITION FOR THE TAB AND `--list`, because the CLI's order is documented as the tab's and
/// two copies of a comparator drift. An unreadable expression sorts last rather than refusing the
/// list: a hand-edited typo must not take the other tasks off the tab with it.
pub fn sort_key(entry: &ScheduleEntry) -> u32 {
    crate::schedule::cron::parse(&entry.cron)
        .ok()
        .and_then(|cron| cron.first_sod())
        .unwrap_or(u32::MAX)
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

/// THE RUNTIME FILE, pmd's to write: the occurrence each entry last SPENT.
///
/// Separate from [`Schedules`] because they have different writers, which is the same split
/// `config.json` and `state.json` keep for a session.
/// → `docs/DESIGN.md`, "Ownership and writes".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerState {
    /// Entry id -> the INSTANT of the last occurrence it processed. At or before this is spent.
    ///
    /// AN INSTANT, NOT A DAY INDEX, and that is the whole reason cron works. A day index can only
    /// say "today is done"; it cannot say "09:00 is done and 09:20 is not", so every expression
    /// firing more than once a day collapsed to one firing — silently, because `occurrence_id`
    /// hashed the day and the broker's claim then deduped the rest away.
    /// → `docs/decisions.md`, "a scheduled occurrence is keyed by its instant, not by its day".
    #[serde(default)]
    pub fired_at: BTreeMap<String, Epoch>,
    /// Entry id -> the local day index it last processed, which is what a build before `fired_at`
    /// wrote and reads.
    ///
    /// KEPT, NOT MIGRATED AWAY, for two reasons a serde conversion cannot serve. A day index only
    /// means something IN A ZONE, and this file does not know each entry's — that is per-entry, in
    /// [`ScheduleEntry::tz_offset_secs`] — so [`spent_before`] resolves it in the fire loop, where
    /// the zone is in hand. And a build that is rolled back reads this key and nothing else, so
    /// dropping it would make a downgrade re-fire every task once.
    ///
    /// `pmtui-codex` measured both halves of getting this wrong. Over-stamping in serde to "the end
    /// of that day in the easternmost zone" lost TWO midnights for a `0 0 * * *` entry at UTC+14;
    /// under-stamping let a spent day fire again at a western offset the CLI accepts.
    ///
    /// shortcut: IT IS RESOLVED IN THE ZONE THE ENTRY KEEPS NOW, which is the only zone there is.
    /// A day index does not record the zone it was written in, so changing an entry's zone between
    /// the last old-build sweep and the first new one can spend a different day and duplicate ONE
    /// firing. `pmtui-codex` verified 691,204 unchanged-zone combinations pass, and reproduced the
    /// duplicate by moving an entry from UTC-10 to UTC+14 across that boundary. Upgrade it by
    /// stamping the zone beside the day, which only a build that still wrote `fired_day` could have
    /// done. Bounding it conservatively instead is the over-stamp that lost two midnights.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fired_day: BTreeMap<String, i64>,
    #[serde(default)]
    pub updated_at: Epoch,
}

impl SchedulerState {
    /// The instant at or before which `id`'s occurrences are spent, read in `zone`.
    ///
    /// `fired_at` wins where it exists, because it is the newer writer's answer and says strictly
    /// more. A legacy day `D` means every instant of local day `D` is spent, which is exactly the
    /// last instant of that day in THIS entry's zone — computed here rather than at parse time,
    /// since only the caller knows the zone. Saturating, because a corrupt file can hold
    /// `i64::MAX` and an overflow panicked pmd in debug.
    pub fn spent_before(&self, id: &str, zone: i64) -> Option<Epoch> {
        if let Some(at) = self.fired_at.get(id) {
            return Some(*at);
        }
        let day = *self.fired_day.get(id)?;
        Some(
            day.saturating_add(1)
                .saturating_mul(86_400)
                .saturating_sub(zone)
                .saturating_sub(1),
        )
    }

    /// Record `occurrence` as spent for `id`, in both spellings.
    ///
    /// THE LEGACY KEY IS WRITTEN TOO, so a build rolled back to the day index still sees a latch
    /// and does not re-fire what this one already sent. It costs one integer per entry.
    pub fn spend(&mut self, id: &str, occurrence: Epoch, zone: i64, now: Epoch) {
        self.fired_at.insert(id.to_string(), occurrence);
        self.fired_day.insert(
            id.to_string(),
            crate::clock::local_day_index(occurrence, zone),
        );
        self.updated_at = now;
    }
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
        // The literal spelling, for the reason `registry_socket_lock_path` gives: resolving a
        // HASHED name renames it, and a scheduled job already running would be left on a server
        // the new name does not point to.
        crate::lease::fnv64(registry.as_os_str().as_bytes())
    )
}

/// Suffixed rather than joined, so the path is derived the same way
/// [`crate::lease::spawn_broker_lock_path`] derives the broker lock and a registry in any directory
/// keeps its scheduler files next to it. Under the registry's real spelling, for the reason that
/// function's [`crate::lease::canonical_registry`] gives: an alias would put this fleet's requests
/// in a directory its own broker does not watch.
fn sibling(registry: &Path, suffix: &str) -> PathBuf {
    let mut name = crate::lease::canonical_registry(registry).into_os_string();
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

/// What a scheduled task's LAST run came to.
///
/// THE ONLY SURFACE LEFT ONCE THE JOB RETIRES. A job that succeeds has its row and its `job.log`
/// deleted (`docs/SPEC.md`'s outcome table), so for the commonest case — a nightly task that works
/// — the receipt is the one thing that outlives the run. Without this the Scheduler tab could say
/// when a task runs NEXT and never whether it has ever worked.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastRun {
    /// The receipt's own state. A TERMINAL one (`done`, `needs_human`, `failed`,
    /// `ended_without_result`, `cancelled`) is an outcome; the rest mean the run is still in
    /// flight, which the column words differently.
    pub state: crate::spawn::ReceiptState,
    /// What the job reported, where it reported. Bounded at write time by `spawn::SUMMARY_MAX`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// THE OCCURRENCE THIS RUN WAS FOR, not when its receipt was last touched. The column says
    /// which firing it is reporting on, and a retried receipt write would otherwise move the time
    /// a human reads as "when it ran".
    pub occurrence: Epoch,
}

/// The LAST RUN of one entry, read from the receipt that run left behind.
///
/// BY COMPUTING THE REQUEST ID, NOT BY SCANNING. `fire::occurrence_id` is derived from
/// `(entry_id, occurrence)` and the scheduler state records the occurrence each entry last spent,
/// so the receipt is found by NAME: one file read per entry, and no attribution guesswork. Scanning
/// the directory and matching `session.spawned_by` was the alternative, and it cannot attribute a
/// receipt that never got as far as a session — the exact receipts a human most wants to see.
///
/// `None` whenever anything is missing or unreadable: an entry that has never fired, a state file
/// that is absent, a receipt cleaned up behind a retired job. Every one of those means "nothing to
/// report", and none of them is an error worth a row of its own.
/// The request id one `(entry, occurrence)` pair names — the same derivation the supervisor
/// publishes under, so a reader can find that run's receipt by NAME.
///
/// Published so a caller does not reach into `fire` for it. It is the whole reason [`last_run`]
/// needs no directory scan.
pub fn occurrence_id_for(entry_id: &str, occurrence: Epoch) -> String {
    fire::occurrence_id(entry_id, occurrence)
}

pub fn last_run(registry: &Path, entry_id: &str) -> Option<LastRun> {
    let state: SchedulerState = crate::state::read_json(&state_path(registry)).ok()?;
    let occurrence = *state.fired_at.get(entry_id)?;
    let dir = crate::spawn::requests_dir(&request_root(registry));
    let id = occurrence_id_for(entry_id, occurrence);
    let receipt = crate::spawn::read_receipt(&dir, &id).ok().flatten()?;
    Some(LastRun {
        state: receipt.state,
        summary: receipt.result.map(|r| r.summary),
        occurrence,
    })
}

pub mod fire;

#[cfg(test)]
mod tests;

/// What to add to a read failure when THIS process may be too old to understand the file.
///
/// A role holder keeps its lease for a process life, so an upgrade plus a schema change wedges it
/// silently: it parses the new file with the old structs and every occurrence fails. Measured on a
/// live fleet — five scheduled firings failed against a valid file, and the message named only the
/// path, so the cause took an hour to find. Asked only WHERE A READ ALREADY FAILED, which is rare,
/// so this is never a poll and never decides anything.
/// → `docs/decisions.md`, "a process that predates its file should say so".
pub fn stale_code_hint() -> &'static str {
    hint_for(crate::selfexec::running_a_replaced_binary())
}

/// The sentence for a given answer, so both arms are reachable from a test. The live answer is
/// about THIS process and is `false` for any test runner, which is the whole reason this is split.
pub fn hint_for(running_replaced_code: bool) -> &'static str {
    if running_replaced_code {
        " This process is running a binary that has since been replaced, so it may predate the \
         file's current form: restart it before looking further."
    } else {
        ""
    }
}
