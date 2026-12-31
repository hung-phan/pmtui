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

mod fire;

/// A LEGACY LATCH STILL SUPPRESSES WHAT IT SPENT. `fired_day` held a day index, and the migration
/// over-stamps to the end of that day in the easternmost zone: losing one firing is recoverable and
/// duplicating one is not, and this file does not know which zone each entry keeps.
#[test]
fn a_day_index_latch_migrates_to_an_instant_that_covers_its_day() {
    let state: SchedulerState =
        serde_json::from_str(r#"{"fired_day":{"e1":20452},"updated_at":7}"#).expect("parsed");

    let stamped = *state.fired_at.get("e1").expect("migrated");
    assert_eq!(state.updated_at, 7);
    assert!(
        stamped >= 20_453 * 86_400,
        "every instant of day 20452 is spent in every zone, however far east"
    );
    assert!(
        stamped <= 20_454 * 86_400,
        "and it over-stamps by at most one day, so at most one firing is lost"
    );
    let written = serde_json::to_string(&state).unwrap();
    assert!(
        !written.contains("fired_day"),
        "the legacy key does not survive a round trip: {written}"
    );
}

/// AN INSTANT BEATS A DAY for an id written by both, because the instant is the newer writer's
/// answer and the day index cannot say anything the instant does not.
#[test]
fn an_id_in_both_latches_keeps_the_instant() {
    let state: SchedulerState =
        serde_json::from_str(r#"{"fired_at":{"e1":99},"fired_day":{"e1":20452}}"#).expect("parsed");

    assert_eq!(state.fired_at.get("e1"), Some(&99));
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
