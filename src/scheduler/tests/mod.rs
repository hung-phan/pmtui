use super::*;

/// EVERY SCHEDULER FILE SITS BESIDE THE REGISTRY IT DESCRIBES, derived by suffix the way the broker
/// lock is. A registry outside `~/.config` then keeps its scheduler files with it instead of
/// scattering them into a fixed directory, which is what a test fixture and a second fleet both
/// depend on.
#[test]
fn every_scheduler_path_is_a_sibling_of_the_registry() {
    let reg = Path::new("/tmp/fleet/registry.json");

    assert_eq!(
        schedules_path(reg),
        Path::new("/tmp/fleet/registry.json.schedules.json")
    );
    assert_eq!(
        state_path(reg),
        Path::new("/tmp/fleet/registry.json.scheduler-state.json")
    );
    assert_eq!(
        request_root(reg),
        Path::new("/tmp/fleet/registry.json.scheduler")
    );
}

/// A SECOND REGISTRY IS A SECOND SCHEDULER. Two fleets on one machine must not share a latch, or
/// one fleet's firing spends the other's day.
#[test]
fn two_registries_never_share_a_scheduler_file() {
    let a = state_path(Path::new("/tmp/a/registry.json"));
    let b = state_path(Path::new("/tmp/b/registry.json"));
    assert_ne!(a, b);
}

/// THE JOB SERVER IS A tmux NAME, so it is hashed rather than suffixed — and it is still keyed by
/// the registry, so a second fleet gets a second server and neither can see the other's panes.
#[test]
fn the_job_socket_is_a_tmux_name_keyed_by_the_registry() {
    let socket = job_socket(Path::new("/tmp/fleet/registry.json"));

    assert!(socket.starts_with("pm-sched-"), "{socket}");
    assert!(
        socket
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "a `tmux -L` name, with no path separator in it: {socket}"
    );
    assert_eq!(
        socket,
        job_socket(Path::new("/tmp/fleet/registry.json")),
        "stable, because a row records it and a later dashboard re-derives it"
    );
    assert_ne!(socket, job_socket(Path::new("/tmp/other/registry.json")));
}

/// An entry written by an older build carries no `enabled`, and the absent value must mean ON. A
/// default of `false` would silently stop every task a build upgrade carried forward.
#[test]
fn an_entry_with_no_enabled_field_is_enabled() {
    let entry: ScheduleEntry = serde_json::from_str(
        r#"{"id":"e1","folder":"/tmp/proj","at_sod":32400,"task":"triage the backlog"}"#,
    )
    .expect("parsed");

    assert!(entry.enabled);
    assert_eq!(
        entry.cron, "0 9 * * *",
        "a legacy at_sod IS a cron expression, and the migration is lossless"
    );
    assert_eq!(entry.task, "triage the backlog");
}

/// An empty or absent list parses, so a first run reads the file it is about to create.
#[test]
fn an_absent_entry_list_reads_as_no_entries() {
    let empty: Schedules = serde_json::from_str("{}").expect("parsed");
    assert!(empty.entries.is_empty());

    let state: SchedulerState = serde_json::from_str("{}").expect("parsed");
    assert!(state.fired_at.is_empty());
}

/// The two files round-trip, which is the whole contract between the two writers.
#[test]
fn both_files_round_trip_through_json() {
    let schedules = Schedules {
        entries: vec![ScheduleEntry {
            tz_offset_secs: None,
            id: "e1".into(),
            folder: PathBuf::from("/tmp/proj"),
            cron: "0 9 * * *".into(),
            task: "sweep the inbox".into(),
            agent: None,
            model: None,
            enabled: false,
        }],
        deleted: vec!["sched-gone".into()],
    };
    let back: Schedules =
        serde_json::from_str(&serde_json::to_string(&schedules).unwrap()).unwrap();
    assert_eq!(back, schedules);

    let mut state = SchedulerState::default();
    state.fired_at.insert("e1".into(), 1_766_998_200);
    state.updated_at = 1_767_000_000;
    let back: SchedulerState =
        serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
    assert_eq!(back, state);
}

mod engine_choice;
mod fire;

/// A LEGACY LATCH IS RESOLVED IN THE ENTRY'S ZONE, not at parse time. A day index means "every
/// instant of local day D is spent", which is the last instant of that day in THAT entry's zone —
/// and this file does not know it.
///
/// REGRESSION, measured by `pmtui-codex` against both ways of getting it wrong. Over-stamping in
/// serde to the end of day D in the easternmost zone lost TWO midnights for `0 0 * * *` at UTC+14;
/// under-stamping let a spent day fire again at a western offset the CLI accepts.
#[test]
fn a_legacy_day_is_spent_in_the_zone_the_entry_keeps() {
    let state: SchedulerState =
        serde_json::from_str(r#"{"fired_day":{"e1":20452},"updated_at":7}"#).expect("parsed");
    assert_eq!(state.updated_at, 7);
    assert!(
        state.fired_at.is_empty(),
        "nothing is migrated at parse time"
    );

    for zone in [-12 * 3_600, -8 * 3_600, 0, 7 * 3_600, 14 * 3_600] {
        let spent = state
            .spent_before("e1", zone)
            .expect("the legacy day answers");
        let day_starts = 20_452 * 86_400 - zone;
        assert!(
            spent >= day_starts && spent < day_starts + 86_400,
            "at {zone} the mark must be inside local day 20452, got {spent}"
        );
    }
}

/// THE EASTERN ZONE THAT LOST TWO MIDNIGHTS. Every local midnight after day D must fire; only the
/// ones up to and including D are spent.
#[test]
fn a_legacy_day_at_the_eastern_extreme_spends_only_its_own_day() {
    use crate::schedule::{Due, cron, due};

    let state: SchedulerState =
        serde_json::from_str(r#"{"fired_day":{"e1":20000}}"#).expect("parsed");
    let zone = 14 * 3_600;
    let spent = state.spent_before("e1", zone);
    let midnight = cron::parse("0 0 * * *").expect("parses");

    for step in 1..=3 {
        let local_midnight = (20_000 + step) * 86_400 - zone;
        assert_eq!(
            due(&midnight, spent, local_midnight + 5, zone),
            Due::Fire(local_midnight),
            "local midnight of day {} must fire",
            20_000 + step
        );
    }
    let own_midnight = 20_000 * 86_400 - zone;
    assert_eq!(
        due(&midnight, spent, own_midnight + 5, zone),
        Due::Idle,
        "its own day stays spent"
    );
}

/// `fired_at` SAYS STRICTLY MORE, so it wins wherever it exists.
#[test]
fn an_id_in_both_latches_keeps_the_instant() {
    let state: SchedulerState =
        serde_json::from_str(r#"{"fired_at":{"e1":99},"fired_day":{"e1":20452}}"#).expect("parsed");

    assert_eq!(state.spent_before("e1", 0), Some(99));
}

/// A CORRUPT DAY INDEX MUST NOT PANIC pmd. `i64::MAX * 86_400` overflowed in debug, which is a
/// supervisor crash on a file anyone can hand-edit. Found by `pmtui-codex`.
#[test]
fn a_corrupt_day_index_saturates_rather_than_panicking() {
    let state: SchedulerState =
        serde_json::from_str(r#"{"fired_day":{"e1":9223372036854775807}}"#).expect("parsed");

    // The exact value does not matter and MAX - 1 is what the final `- 1` leaves; not panicking,
    // and still reading as "everything is spent", is the whole requirement.
    assert_eq!(state.spent_before("e1", 0), Some(i64::MAX - 1));
    assert_eq!(state.spent_before("e1", -86_400), Some(i64::MAX - 1));
}

/// SPENDING WRITES BOTH SPELLINGS, so a build rolled back to the day index still sees a latch and
/// does not re-fire what this one already sent.
#[test]
fn spending_an_occurrence_records_the_legacy_day_too() {
    let mut state = SchedulerState::default();
    let zone = 7 * 3_600;
    let occurrence = 20_452 * 86_400 - zone + 9 * 3_600;

    state.spend("e1", occurrence, zone, 1_767_000_000);

    assert_eq!(state.fired_at.get("e1"), Some(&occurrence));
    assert_eq!(
        state.fired_day.get("e1"),
        Some(&20_452),
        "an older build reads this key and nothing else"
    );
    assert_eq!(state.updated_at, 1_767_000_000);
}

/// AN ENTRY WITH NEITHER FIELD REFUSES ONLY ITSELF. Defaulting to midnight would fire a task at an
/// hour nobody chose; an empty rule fails `cron_refusal` and is skipped.
#[test]
fn an_entry_with_no_rule_at_all_is_unreadable_rather_than_midnight() {
    let entry: ScheduleEntry =
        serde_json::from_str(r#"{"id":"e1","folder":"/tmp","task":"x"}"#).expect("parsed");

    assert_eq!(entry.cron, "");
    assert!(crate::scheduler::cron_refusal(&entry.cron).is_some());
}

/// `when_to_cron` IS THE ONE DOOR, so the form and the CLI cannot disagree.
#[test]
fn a_typed_time_and_a_typed_rule_both_become_a_rule() {
    use crate::scheduler::when_to_cron;

    assert_eq!(when_to_cron("09:00").as_deref(), Ok("0 9 * * *"));
    assert_eq!(when_to_cron("  09:00  ").as_deref(), Ok("0 9 * * *"));
    assert_eq!(when_to_cron("*/15 * * * *").as_deref(), Ok("*/15 * * * *"));
    // WHITESPACE PICKS THE MESSAGE: no gaps means it was meant to be a time.
    assert!(when_to_cron("9am").unwrap_err().contains("HH:MM"));
    assert!(when_to_cron("0 9 * *").unwrap_err().contains("five"));
}

/// A PLAIN DAILY RULE CARRIES BOTH FIELDS, so one registry can be shared with a build that predates
/// `cron`. `M H * * *` means exactly what `at_sod` meant, so neither build is lied to.
///
/// REGRESSION, measured by `pmtui-codex`: a new dashboard sent `--expect` in the new shape and the
/// installed pre-cron v0.5.3 CLI refused it with exit 2, "missing field at_sod", on a task-only edit
/// with NO competing write at all. Cross-version edit and delete were simply impossible.
#[test]
fn a_daily_rule_serializes_the_legacy_field_too() {
    let entry = ScheduleEntry {
        tz_offset_secs: Some(25_200),
        id: "e1".into(),
        folder: PathBuf::from("/tmp/proj"),
        cron: "0 9 * * *".into(),
        task: "sweep".into(),
        agent: None,
        model: None,
        enabled: true,
    };

    let json = serde_json::to_string(&entry).expect("serialises");
    assert!(json.contains(r#""cron":"0 9 * * *""#), "{json}");
    assert!(json.contains(r#""at_sod":32400"#), "{json}");
    assert_eq!(
        serde_json::from_str::<ScheduleEntry>(&json).expect("round trips"),
        entry
    );
}

/// A RULE WITH NO HONEST `at_sod` OMITS IT, and an older build then refuses that entry rather than
/// firing it once a day at an hour nobody chose.
#[test]
fn a_rule_that_is_not_a_daily_time_omits_the_legacy_field() {
    for cron in [
        "*/15 * * * *",
        "0 9 * * mon-fri",
        "30 6,18 * * *",
        "0 0 1 * *",
    ] {
        let entry = ScheduleEntry {
            tz_offset_secs: None,
            id: "e1".into(),
            folder: PathBuf::from("/tmp/proj"),
            cron: cron.into(),
            task: "sweep".into(),
            agent: None,
            model: None,
            enabled: true,
        };
        let json = serde_json::to_string(&entry).expect("serialises");
        assert!(
            !json.contains("at_sod"),
            "{cron:?} has no daily time, so it must not claim one: {json}"
        );
    }
}

/// `daily_sod` IS EXACTLY THE INVERSE OF `daily_at`, for every minute of the day.
#[test]
fn every_daily_time_round_trips_through_the_rule_and_back() {
    for minute in 0..1_440_u32 {
        let sod = minute * 60;
        let rule = crate::scheduler::daily_at(sod);
        let parsed = crate::schedule::cron::parse(&rule).expect("daily_at always parses");
        assert_eq!(parsed.daily_sod(), Some(sod), "{rule} did not invert");
    }
}

/// A TASK'S LAST RUN IS FOUND BY NAME, NOT BY SCANNING. `fire::occurrence_id` is derived from
/// `(entry id, occurrence)` and the state file records the occurrence each entry last spent, so the
/// receipt is read by path: one file per entry, and no guessing which receipt belonged to which
/// task. The alternative — scan the directory and match `session.spawned_by` — cannot attribute a
/// receipt that never got as far as a session, which is exactly the run a human most wants to see.
///
/// AND EVERY MISSING PIECE IS "NOTHING TO REPORT", NOT AN ERROR: a task that never fired, a state
/// file that is not there, a receipt cleaned up behind a retired job. None of those is worth a row.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
#[test]
fn a_tasks_last_run_is_read_from_the_receipt_that_run_left() {
    use crate::spawn::{JobOutcome, JobResult, ReceiptState, SpawnReceipt};
    let dir = tempfile::tempdir().unwrap();
    let registry = dir.path().join("registry.json");
    let occurrence: Epoch = 1_700_000_000;

    // NOTHING HAS FIRED YET, which is not an error and not a run.
    assert_eq!(
        last_run(&registry, "sched-1"),
        None,
        "a task that has never fired reports nothing"
    );

    let mut state = SchedulerState::default();
    state.fired_at.insert("sched-1".into(), occurrence);
    crate::state::write_json_atomic(&state_path(&registry), &state).unwrap();

    // FIRED, BUT THE RECEIPT IS GONE — a retired job takes its receipt with it.
    assert_eq!(
        last_run(&registry, "sched-1"),
        None,
        "a spent occurrence with no receipt still reports nothing"
    );

    let requests = crate::spawn::requests_dir(&request_root(&registry));
    std::fs::create_dir_all(&requests).unwrap();
    let id = occurrence_id_for("sched-1", occurrence);
    crate::spawn::write_receipt(
        &requests,
        &SpawnReceipt {
            schema_version: crate::spawn::SCHEMA_VERSION,
            request_id: id.clone(),
            state: ReceiptState::Done,
            claimed_by: None,
            session: None,
            launch_state: None,
            error: None,
            next_action: None,
            args_hash: None,
            kind: crate::registry::LaunchKind::Job,
            result: Some(JobResult {
                outcome: JobOutcome::Done,
                summary: "swept the overnight failures".into(),
                detail: None,
            }),
            work: None,
            updated_at: 1_700_000_900,
        },
    )
    .unwrap();

    let run = last_run(&registry, "sched-1").expect("the receipt is there to be read");
    assert_eq!(run.state, ReceiptState::Done);
    assert_eq!(run.summary.as_deref(), Some("swept the overnight failures"));
    // THE OCCURRENCE, NOT THE RECEIPT'S OWN STAMP. The column says which firing it reports on, and
    // a retried receipt write would otherwise move what a human reads as "when it ran".
    assert_eq!(
        run.occurrence, occurrence,
        "the run is dated by the firing it was for, not by when its receipt was last touched"
    );

    // ANOTHER TASK'S ID FINDS NOTHING, because the id is part of the hash.
    assert_eq!(last_run(&registry, "sched-2"), None);
}
