//! A session's daily schedule, kept by the tick as one published spawn request per local day.

use super::*;
use crate::job_engine::appointment::occurrence_id;
use crate::spawn;
use crate::state::Schedule;

const NINE: u32 = 9 * 3_600;
const DAY: i64 = 86_400;

fn at(day: i64, sod: u32) -> Epoch {
    day * DAY + i64::from(sod)
}

/// A session scheduled for 09:00 at UTC+0, parked until far past every instant used here, so a
/// firing cannot depend on the heartbeat being due.
fn scheduled(now: Epoch) -> Fx {
    let mut fx = setup_with(Tier::Autopilot, Engine::Claude, None, |l| {
        l.run = JobRun::Monitoring { until: at(100, 0) };
    });
    let mut config: Config = state::read_json(&fx.paths.config()).unwrap();
    config.schedule = Some(Schedule {
        at_sod: NINE,
        task: "  triage the queue  ".into(),
    });
    state::write_json_atomic(&fx.paths.config(), &config).unwrap();
    fx.sched.utc_offset_secs = 0;
    fx.clock.set(now);
    fx
}

fn tick(fx: &mut Fx) {
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
}

fn requests(fx: &Fx) -> Vec<spawn::SpawnRequest> {
    let Ok(entries) = std::fs::read_dir(spawn::requests_dir(&fx.paths.state_dir())) else {
        return Vec::new();
    };
    entries
        .map(|e| e.unwrap().path())
        .map(|p| state::read_json(&p).unwrap())
        .collect()
}

#[test]
fn a_due_schedule_publishes_one_request_and_stamps_the_day() {
    let mut fx = scheduled(at(1, NINE));
    tick(&mut fx);

    let published = requests(&fx);
    assert_eq!(published.len(), 1);
    let request = &published[0];
    assert_eq!(request.request_id, occurrence_id(SESSION_ID, 1));
    assert_eq!(request.parent_session, SESSION_ID);
    assert_eq!(request.created_at, at(1, NINE));
    assert_eq!(request.args.message, "triage the queue");
    assert_eq!(request.args.kind, crate::registry::LaunchKind::Job);
    assert_eq!(ledger(&fx).schedule_fired_day, Some(1));
}

#[test]
fn the_same_day_never_publishes_twice() {
    let mut fx = scheduled(at(1, NINE));
    tick(&mut fx);
    // Removed, so only the ledger latch can hold the next sweeps back, not the publish dedupe.
    std::fs::remove_dir_all(spawn::requests_dir(&fx.paths.state_dir())).unwrap();
    for _ in 0..5 {
        fx.clock.advance(60);
        tick(&mut fx);
    }
    assert_eq!(requests(&fx), Vec::new());

    // A restarted pmd reads the latch back from disk.
    let root = fx._dir.path().to_path_buf();
    fx.sched = JobScheduler::new(SESSION_ID, &root, SESSION_ID, Engine::Claude, None);
    fx.sched.utc_offset_secs = 0;
    tick(&mut fx);
    assert_eq!(requests(&fx), Vec::new());
}

#[test]
fn a_missed_day_is_stamped_and_nothing_is_published() {
    let mut fx = scheduled(at(1, 23 * 3_600));
    tick(&mut fx);
    assert_eq!(requests(&fx), Vec::new());
    assert_eq!(ledger(&fx).schedule_fired_day, Some(1));
}

#[test]
fn three_slept_through_days_publish_one_request() {
    let mut fx = scheduled(at(1, NINE));
    tick(&mut fx);
    fx.clock.set(at(4, NINE));
    tick(&mut fx);
    tick(&mut fx);
    let mut ids: Vec<_> = requests(&fx).into_iter().map(|r| r.request_id).collect();
    ids.sort();
    let mut expected = vec![occurrence_id(SESSION_ID, 1), occurrence_id(SESSION_ID, 4)];
    expected.sort();
    assert_eq!(ids, expected);
}

#[test]
fn an_occurrence_id_is_stable_for_a_day_and_changes_with_day_and_session() {
    let today = occurrence_id(SESSION_ID, 1);
    assert!(spawn::is_valid_request_id(&today), "{today}");
    assert_eq!(today, occurrence_id(SESSION_ID, 1));
    assert_ne!(today, occurrence_id(SESSION_ID, 2));
    assert_ne!(today, occurrence_id("other", 1));
}

#[test]
fn a_publish_failure_spends_the_day_without_failing_the_tick() {
    let mut fx = scheduled(at(1, NINE));
    std::fs::write(
        spawn::requests_dir(&fx.paths.state_dir()),
        "not a directory",
    )
    .unwrap();
    tick(&mut fx);
    assert_eq!(ledger(&fx).schedule_fired_day, Some(1));
}

/// REGRESSION, driven live by `pmtui-codex`: `pmd_drives_row` reads the tier EARLIER in the sweep
/// than this tick re-reads the config, so a flip to Standard in between reached `keep_appointment`
/// and published for an undriven row. The fresher read is the authority.
#[test]
fn a_config_that_says_standard_publishes_nothing_and_spends_no_day() {
    let mut fx = scheduled(at(1, NINE));
    let mut config: Config = state::read_json(&fx.paths.config()).unwrap();
    config.autonomy = Tier::Standard;
    state::write_json_atomic(&fx.paths.config(), &config).unwrap();

    tick(&mut fx);

    assert!(
        requests(&fx).is_empty(),
        "a Standard row must publish nothing, whatever an earlier read of the tier said"
    );
    assert_eq!(
        ledger(&fx).schedule_fired_day,
        None,
        "and the day must NOT be spent, so re-enabling Autopilot inside the window still fires"
    );
}
