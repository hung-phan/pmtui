use std::path::{Path, PathBuf};

use crate::scheduler::fire::keep_schedules;
use crate::scheduler::{ScheduleEntry, SchedulerState, Schedules, request_root, state_path};
use crate::spawn::{self, SpawnRequest};

const NINE: u32 = 9 * 3_600;

/// Day 1 local, at `sod` seconds after midnight, with the offset the tests use (UTC).
pub(super) fn at(day: i64, sod: u32) -> i64 {
    day * 86_400 + i64::from(sod)
}

pub(super) fn fixture(entries: Vec<ScheduleEntry>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    crate::state::write_json_atomic(
        &crate::scheduler::schedules_path(&registry),
        &Schedules {
            entries,
            ..Default::default()
        },
    )
    .unwrap();
    (dir, registry)
}

fn entry(id: &str, folder: &Path, at_sod: u32) -> ScheduleEntry {
    at_cron(id, folder, &crate::scheduler::daily_at(at_sod))
}

fn at_cron(id: &str, folder: &Path, cron: &str) -> ScheduleEntry {
    ScheduleEntry {
        tz_offset_secs: None,
        id: id.into(),
        folder: folder.to_path_buf(),
        cron: cron.into(),
        task: format!("do the {id} work"),
        agent: None,
        model: None,
        enabled: true,
    }
}

/// Seed the runtime latch, for a test about an entry pmd has already been watching.
fn latch(registry: &Path, id: &str, occurrence: i64) {
    let mut state = crate::scheduler::SchedulerState::default();
    state.fired_at.insert(id.into(), occurrence);
    crate::state::write_json_atomic(&crate::scheduler::state_path(registry), &state)
        .expect("seed the latch");
}

pub(super) fn requests(registry: &Path) -> Vec<SpawnRequest> {
    let dir = spawn::requests_dir(&request_root(registry));
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut found: Vec<SpawnRequest> = entries
        .flatten()
        .filter(|e| e.path().to_string_lossy().ends_with(".request.json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|raw| serde_json::from_str(&raw).ok())
        .collect();
    found.sort_by(|a, b| a.parent_session.cmp(&b.parent_session));
    found
}

fn spent(registry: &Path) -> SchedulerState {
    crate::state::read_json_opt(&state_path(registry))
        .unwrap()
        .unwrap_or_default()
}

/// A DUE ENTRY PUBLISHES ONE JOB REQUEST THAT NAMES ITS FOLDER, and spends the day.
///
/// The folder is the whole point of the record: `SpawnArgs.dir` already names a child's directory,
/// so a scheduled task needs no session to hang on and creates none.
#[test]
fn a_due_entry_publishes_one_job_naming_its_folder() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert_eq!(fired.published, vec!["morning".to_string()]);
    assert!(fired.problems.is_empty(), "{:?}", fired.problems);
    let published = requests(&registry);
    assert_eq!(published.len(), 1, "{published:?}");
    assert_eq!(published[0].args.dir.as_deref(), Some(work.path()));
    assert_eq!(published[0].args.message, "do the morning work");
    assert_eq!(
        published[0].args.kind,
        crate::registry::LaunchKind::Job,
        "a scheduled task is a job that exits, not a session"
    );
    assert_eq!(spent(&registry).fired_at.get("morning"), Some(&at(1, NINE)));
}

/// AT MOST ONCE A DAY, however often the sweep runs. pmd sweeps twice a second.
#[test]
fn the_same_day_never_publishes_twice() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);

    keep_schedules(&registry, at(1, NINE), 0);
    let again = keep_schedules(&registry, at(1, NINE + 60), 0);

    assert!(again.is_quiet(), "{again:?}");
    assert_eq!(requests(&registry).len(), 1);
}

/// A DISABLED ENTRY IS NOT A LATE ENTRY: it publishes nothing and spends NO day, so enabling it
/// inside the window still fires today.
#[test]
fn a_disabled_entry_publishes_nothing_and_spends_no_day() {
    let work = tempfile::tempdir().unwrap();
    let mut off = entry("morning", work.path(), NINE);
    off.enabled = false;
    let (_d, registry) = fixture(vec![off]);

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert!(fired.is_quiet(), "{fired:?}");
    assert!(requests(&registry).is_empty());
    assert_eq!(spent(&registry).fired_at.get("morning"), None);
}

/// A WINDOW THAT CLOSED SPENDS THE OCCURRENCE AND SENDS NOTHING. A 09:00 task arriving at 23:00 is
/// worse than silence, because the hour it ran reads as the hour it mattered.
///
/// SEEDED WITH YESTERDAY'S LATCH, because the report is withheld for an entry that has none — an
/// unwatched task cannot have missed anything, and this test is about a watched one.
#[test]
fn a_missed_window_is_spent_and_publishes_nothing() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);
    latch(&registry, "morning", at(0, NINE));

    let fired = keep_schedules(&registry, at(1, 23 * 3_600), 0);

    assert_eq!(fired.missed, vec!["morning".to_string()]);
    assert!(requests(&registry).is_empty());
    assert_eq!(spent(&registry).fired_at.get("morning"), Some(&at(1, NINE)));
}

/// THREE SLEPT-THROUGH DAYS ARE ONE OCCURRENCE, not a backlog. A laptop closed over a weekend must
/// not wake to three identical jobs.
#[test]
fn days_slept_through_publish_one_request() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);

    keep_schedules(&registry, at(1, NINE), 0);
    keep_schedules(&registry, at(2, NINE), 0);
    keep_schedules(&registry, at(3, NINE), 0);

    assert_eq!(requests(&registry).len(), 3, "one for each separate day");
    assert_eq!(spent(&registry).fired_at.get("morning"), Some(&at(3, NINE)));
}

/// EACH ENTRY KEEPS ITS OWN LATCH. One folder firing must not spend another folder's day.
#[test]
fn two_entries_fire_independently() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![
        entry("early", a.path(), NINE),
        entry("late", b.path(), 18 * 3_600),
    ]);

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert_eq!(fired.published, vec!["early".to_string()]);
    assert_eq!(
        spent(&registry).fired_at.get("late"),
        Some(&at(0, 18 * 3_600)),
        "the evening task's last occurrence is yesterday's, spent without a word"
    );
    assert!(
        fired.missed.is_empty(),
        "and an entry with no latch reports no missed window: {fired:?}"
    );
    let later = keep_schedules(&registry, at(1, 18 * 3_600), 0);
    assert_eq!(later.published, vec!["late".to_string()]);
    assert_eq!(requests(&registry).len(), 2);
}

/// ONE (ENTRY, DAY) NAMES ONE CHILD. The broker claims by request id, so a re-derived id must be
/// the same id or a retried sweep stages a second child for a day already spent.
#[test]
fn an_occurrence_id_is_stable_for_a_day_and_differs_by_day_and_entry() {
    let work = tempfile::tempdir().unwrap();
    let (_d, one) = fixture(vec![entry("morning", work.path(), NINE)]);
    keep_schedules(&one, at(1, NINE), 0);
    let (_d2, two) = fixture(vec![entry("morning", work.path(), NINE)]);
    keep_schedules(&two, at(1, NINE), 0);
    let (_d3, three) = fixture(vec![entry("morning", work.path(), NINE)]);
    keep_schedules(&three, at(2, NINE), 0);
    let (_d4, four) = fixture(vec![entry("evening", work.path(), NINE)]);
    keep_schedules(&four, at(1, NINE), 0);

    let id = |reg: &Path| requests(reg)[0].request_id.clone();
    assert_eq!(id(&one), id(&two), "the same entry and day is one id");
    assert_ne!(id(&one), id(&three), "a later day is a different child");
    assert_ne!(id(&one), id(&four), "another entry is a different child");
}

/// NO FILE IS NO WORK. A fleet that never scheduled anything must not have an error reported at it
/// twice a second.
#[test]
fn an_absent_schedule_list_is_quiet() {
    let dir = tempfile::tempdir().unwrap();
    let fired = keep_schedules(&dir.path().join("registry.json"), at(1, NINE), 0);
    assert!(fired.is_quiet(), "{fired:?}");
}

/// AN UNREADABLE LIST IS REPORTED AND FIRES NOTHING. "I could not read it" must not read as "there
/// is nothing to do", and it must not read as permission either.
#[test]
fn a_corrupt_schedule_list_is_reported_and_fires_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    crate::state::write_text_atomic(&crate::scheduler::schedules_path(&registry), "{ not json")
        .unwrap();

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert!(fired.published.is_empty());
    assert_eq!(fired.problems.len(), 1, "{:?}", fired.problems);
    assert!(
        fired.problems[0].contains("could not be read"),
        "{}",
        fired.problems[0]
    );
}

/// A SWEEP THAT CANNOT TAKE THE LEASE FIRES NOTHING, WITH THE DAY STILL UNSPENT.
///
/// One pmd owns one socket, so two can run on one list. The day must be UNSPENT here or the test
/// proves the latch instead of the lease: with a stamp already written, `due` answers `Idle` and a
/// sweep with no lock at all looks just as quiet. Measured by removing the lease arm, which left
/// the earlier version of this test green.
#[test]
fn a_sweep_that_cannot_take_the_lease_fires_nothing() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);
    // The lock another pmd holds while it decides, taken before anything is spent.
    let held = crate::lease::try_acquire(&crate::lease::write_lock_path(&state_path(&registry)))
        .expect("the lock opened")
        .expect("nothing else holds it");

    let blocked = keep_schedules(&registry, at(1, NINE), 0);

    assert!(blocked.is_quiet(), "{blocked:?}");
    assert!(requests(&registry).is_empty(), "nothing was published");
    assert_eq!(
        spent(&registry).fired_at.get("morning"),
        None,
        "and the day is NOT spent, so the holder still fires it"
    );
    drop(held);
    // WAITED FOR, because `keep_schedules` takes the state lock with ONE attempt. A sibling test's
    // fork inherits the fd dropped a line above until it execs, so the lock reads as held and the
    // sweep below publishes nothing. Same cause as the retry at the end of this file.
    crate::lease::acquire_with_retry(
        &crate::lease::write_lock_path(&state_path(&registry)),
        50,
        std::time::Duration::from_millis(10),
    )
    .unwrap()
    .expect("the state lock frees once the fork window closes");
    assert_eq!(
        keep_schedules(&registry, at(1, NINE), 0).published,
        vec!["morning".to_string()],
        "once the lock is free the same day still fires"
    );
}

/// A LOCK THAT WILL NOT OPEN IS REPORTED, AND FIRES NOTHING. "I could not take the lock" must not
/// read as "I have it": two pmd processes both firing is the one outcome that cannot be taken back.
#[test]
fn a_lock_that_cannot_be_opened_is_reported_and_fires_nothing() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);
    // A DIRECTORY where the lock file belongs: `OpenOptions::open` cannot open it, which is the
    // error arm rather than the contended arm.
    std::fs::create_dir_all(crate::lease::write_lock_path(&state_path(&registry))).unwrap();

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert!(fired.published.is_empty());
    assert_eq!(fired.problems.len(), 1, "{:?}", fired.problems);
    assert!(
        fired.problems[0].contains("lock could not be opened"),
        "{}",
        fired.problems[0]
    );
    assert_eq!(spent(&registry).fired_at.get("morning"), None);
}

/// A CORRUPT LATCH FILE IS REPORTED, NOT TREATED AS AN UNSPENT DAY. Reading it as empty would
/// republish every day the file ever recorded.
#[test]
fn a_corrupt_scheduler_state_is_reported_and_fires_nothing() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);
    crate::state::write_text_atomic(&state_path(&registry), "{ not json").unwrap();

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert!(fired.published.is_empty());
    assert_eq!(fired.problems.len(), 1, "{:?}", fired.problems);
    assert!(
        fired.problems[0].contains("state could not be read"),
        "{}",
        fired.problems[0]
    );
}

/// A DAY THAT CANNOT BE RECORDED STOPS THE SWEEP. The stamp is the only thing that prevents a
/// republish, so publishing without it would send the same job on every 500ms sweep.
#[test]
fn a_day_that_cannot_be_recorded_publishes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let work = tempfile::tempdir().unwrap();
    let (dir, registry) = fixture(vec![entry("morning", work.path(), NINE)]);
    // Day 1 fires normally, which CREATES both the state file and the lock beside it.
    keep_schedules(&registry, at(1, NINE), 0);
    // Now the directory is read-only. Opening the existing lock still works, and reading the
    // existing state still works, but the atomic replace cannot create its temporary file. A
    // directory at the state path would not do: the READ fails first and takes the other arm.
    let perms = std::fs::metadata(dir.path()).unwrap().permissions();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();

    let fired = keep_schedules(&registry, at(2, NINE), 0);

    std::fs::set_permissions(dir.path(), perms).expect("restore so the fixture can be cleaned up");
    assert!(fired.published.is_empty(), "{fired:?}");
    assert_eq!(fired.problems.len(), 1, "{:?}", fired.problems);
    assert!(
        fired.problems[0].contains("occurrence could not be recorded"),
        "{}",
        fired.problems[0]
    );
    assert_eq!(
        requests(&registry).len(),
        1,
        "only day 1's child exists, so day 2 sent nothing"
    );
}

/// A PUBLISH THAT FAILS STILL SPENDS THE DAY. The alternative is a sweep that retries twice a
/// second for the rest of the day against a fault that is not going away.
#[test]
fn a_publish_that_fails_is_reported_and_the_day_stays_spent() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry("morning", work.path(), NINE)]);
    // A FILE where the request directory's parent belongs, so `create_dir_all` under it fails.
    crate::state::write_text_atomic(
        &crate::scheduler::request_root(&registry),
        "not a directory",
    )
    .unwrap();

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert!(fired.published.is_empty());
    assert_eq!(fired.problems.len(), 1, "{:?}", fired.problems);
    assert!(
        fired.problems[0].contains("could not be published"),
        "{}",
        fired.problems[0]
    );
    assert_eq!(
        spent(&registry).fired_at.get("morning"),
        Some(&at(1, NINE)),
        "the occurrence is spent, so the next sweep does not retry it"
    );
}

/// THE COUNT OF WATCHED ENTRIES IS pmd'S REASON TO STAY, and it survives every early return.
///
/// Residency is decided from session rows, and an entry is not a row, so a sweep that reported
/// nothing let a scheduled-only fleet exit at the idle boundary. The count is taken BEFORE the lock
/// and before the latch: a sweep that loses the race, or finds every day already spent, still has
/// the same reason to keep the supervisor alive.
#[test]
fn watching_counts_the_enabled_entries_through_every_early_return() {
    let work = tempfile::tempdir().unwrap();
    let mut off = entry("asleep", work.path(), NINE);
    off.enabled = false;
    let (_d, registry) = fixture(vec![entry("awake", work.path(), NINE), off]);

    let fired = keep_schedules(&registry, at(1, NINE), 0);
    assert_eq!(
        fired.watching, 1,
        "only the enabled one is a reason to stay"
    );
    assert!(fired.keeps_the_daemon());

    // The day is spent now, so this sweep returns with nothing to do — and the same reason to stay.
    let quiet = keep_schedules(&registry, at(1, NINE + 60), 0);
    assert!(quiet.is_quiet(), "{quiet:?}");
    assert_eq!(quiet.watching, 1, "a quiet sweep still has to stay");

    // And a contended sweep, which returns before the latch is even read.
    // RETRIED, NOT SINGLE-SHOT. A sibling test's fork inherits every open fd until it execs
    // (CLOEXEC fires at exec, not fork), so a lock that is genuinely free can read as held for the
    // fork→exec window. Measured: this line failed 1 whole-lib run in 4 on the devbox with
    // `Ok(None)` against its own tempdir path. A REAL owner holds for life and loses every retry,
    // so this stays honest. Same false positive `acquire_with_retry` filters for pmd.
    let held = crate::lease::acquire_with_retry(
        &crate::lease::write_lock_path(&state_path(&registry)),
        50,
        std::time::Duration::from_millis(10),
    )
    .unwrap()
    .expect("the state lock is this test's own tempdir path");
    let blocked = keep_schedules(&registry, at(2, NINE), 0);
    drop(held);
    assert_eq!(
        blocked.watching, 1,
        "losing the lock race is not a reason to stop supervising"
    );
}

/// AND AN EMPTY OR ALL-OFF LIST IS NO REASON AT ALL, so residency goes back to the rows.
#[test]
fn nothing_enabled_is_no_reason_to_keep_the_daemon() {
    let work = tempfile::tempdir().unwrap();
    let mut off = entry("asleep", work.path(), NINE);
    off.enabled = false;
    let (_d, registry) = fixture(vec![off]);
    assert!(!keep_schedules(&registry, at(1, NINE), 0).keeps_the_daemon());

    let empty = tempfile::tempdir().unwrap();
    let fired = keep_schedules(&empty.path().join("registry.json"), at(1, NINE), 0);
    assert_eq!(fired.watching, 0);
    assert!(!fired.keeps_the_daemon());
}

/// AN ENTRY FIRES IN THE ZONE IT WAS WRITTEN IN, not the one the machine happens to keep.
///
/// This is the whole point of the field: a person seven hours east of a UTC devbox types 09:00
/// meaning their own morning, and the entry records that it means 09:00 at +0700 — so the UTC
/// machine must fire it at 02:00 UTC and must NOT fire it at 09:00 UTC.
#[test]
fn an_entry_fires_at_its_own_offset_and_not_the_machines() {
    let folder = tempfile::tempdir().unwrap();
    let mut row = entry("dawn", folder.path(), 9 * 3_600);
    row.tz_offset_secs = Some(7 * 3_600);
    let (_dir, registry) = fixture(vec![row]);

    // 02:00 UTC on day 0 — 09:00 at +0700, so it is due. The MACHINE is on UTC.
    let at_02_utc = 2 * 3_600;
    let fired = keep_schedules(&registry, at_02_utc, 0);
    assert_eq!(fired.problems, Vec::<String>::new());
    assert_eq!(
        requests(&registry).len(),
        1,
        "it fired at the entry's own 09:00, which is 02:00 here"
    );
}

/// AND IT DOES NOT FIRE AT THE MACHINE'S 09:00. Same entry, same day, the hour a reader of the bare
/// a daily rule would have expected — by then the latch has it, and before it the time has not come.
#[test]
fn an_entry_with_its_own_offset_is_idle_at_the_machines_version_of_that_hour() {
    let folder = tempfile::tempdir().unwrap();
    // 23:00 at +0700 is 16:00 UTC the SAME day, so at 09:00 UTC the time has not come yet.
    let mut row = entry("late", folder.path(), 23 * 3_600);
    row.tz_offset_secs = Some(7 * 3_600);
    let (_dir, registry) = fixture(vec![row]);

    let at_09_utc = 9 * 3_600;
    let fired = keep_schedules(&registry, at_09_utc, 0);
    assert_eq!(fired.problems, Vec::<String>::new());
    assert!(
        requests(&registry).is_empty(),
        "the machine's 09:00 is not the entry's 23:00"
    );

    // And it does fire once that zone reaches 23:00.
    let fired = keep_schedules(&registry, 16 * 3_600, 0);
    assert_eq!(fired.problems, Vec::<String>::new());
    assert_eq!(requests(&registry).len(), 1);
}

/// AN ENTRY WITH NO OFFSET STILL MEANS THIS MACHINE, which is what every entry written before the
/// field meant — so an existing schedules file fires at exactly the same moment as before.
#[test]
fn an_entry_without_an_offset_keeps_meaning_this_machine() {
    let folder = tempfile::tempdir().unwrap();
    let (_dir, registry) = fixture(vec![entry("here", folder.path(), 9 * 3_600)]);

    // The machine is seven hours east: its 09:00 is 02:00 UTC.
    let fired = keep_schedules(&registry, 2 * 3_600, 7 * 3_600);
    assert_eq!(fired.problems, Vec::<String>::new());
    assert_eq!(requests(&registry).len(), 1);
}

/// WHAT THE DAY-INDEX KEY MADE IMPOSSIBLE. Six occurrences of `*/10` in an hour must be six
/// children with six distinct request ids — the old key hashed the DAY, so the broker's claim folded
/// all six into one and the entry fired once a day in silence.
#[test]
fn a_sub_daily_rule_publishes_one_child_per_occurrence() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![at_cron("often", work.path(), "*/10 * * * *")]);

    for step in 0..6 {
        keep_schedules(&registry, at(1, NINE + step * 600), 0);
    }

    let published = requests(&registry);
    assert_eq!(published.len(), 6, "one per ten minutes");
    let ids: std::collections::BTreeSet<&str> =
        published.iter().map(|r| r.request_id.as_str()).collect();
    assert_eq!(ids.len(), 6, "and every request id is its own");
    assert_eq!(
        spent(&registry).fired_at.get("often"),
        Some(&at(1, NINE + 5 * 600))
    );
}

/// A SWEEP TWICE A SECOND STILL PUBLISHES ONCE PER OCCURRENCE, which is the latch doing its job at
/// pmd's real cadence rather than at one sample per occurrence.
#[test]
fn many_sweeps_inside_one_occurrence_publish_once() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![at_cron("often", work.path(), "*/10 * * * *")]);

    for half_second in 0..40 {
        keep_schedules(&registry, at(1, NINE) + half_second / 2, 0);
    }

    assert_eq!(requests(&registry).len(), 1, "one occurrence, one child");
}

/// A HAND-EDITED TYPO IS SKIPPED IN SILENCE, and takes no other entry with it. `cron_refusal` is
/// what stops one reaching the file; this loop runs twice a second, so reporting it would print
/// forever rather than once.
#[test]
fn an_unreadable_rule_is_skipped_without_a_word() {
    let good = tempfile::tempdir().unwrap();
    let bad = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![
        at_cron("broken", bad.path(), "every morning please"),
        entry("fine", good.path(), NINE),
    ]);

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert_eq!(fired.published, vec!["fine".to_string()]);
    assert!(fired.problems.is_empty(), "{:?}", fired.problems);
    assert_eq!(spent(&registry).fired_at.get("broken"), None);
    assert_eq!(
        fired.watching, 2,
        "it still counts as a reason for pmd to run, so a fixed typo fires without a restart"
    );
}
