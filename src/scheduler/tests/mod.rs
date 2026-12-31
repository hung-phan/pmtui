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
    assert_eq!(entry.at_sod, 32_400);
    assert_eq!(entry.task, "triage the backlog");
}

/// An empty or absent list parses, so a first run reads the file it is about to create.
#[test]
fn an_absent_entry_list_reads_as_no_entries() {
    let empty: Schedules = serde_json::from_str("{}").expect("parsed");
    assert!(empty.entries.is_empty());

    let state: SchedulerState = serde_json::from_str("{}").expect("parsed");
    assert!(state.fired_day.is_empty());
}

/// The two files round-trip, which is the whole contract between the two writers.
#[test]
fn both_files_round_trip_through_json() {
    let schedules = Schedules {
        entries: vec![ScheduleEntry {
            tz_offset_secs: None,
            id: "e1".into(),
            folder: PathBuf::from("/tmp/proj"),
            at_sod: 9 * 3_600,
            task: "sweep the inbox".into(),
            enabled: false,
        }],
        deleted: vec!["sched-gone".into()],
    };
    let back: Schedules =
        serde_json::from_str(&serde_json::to_string(&schedules).unwrap()).unwrap();
    assert_eq!(back, schedules);

    let mut state = SchedulerState::default();
    state.fired_day.insert("e1".into(), 20_452);
    state.updated_at = 1_767_000_000;
    let back: SchedulerState =
        serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
    assert_eq!(back, state);
}

mod fire;
