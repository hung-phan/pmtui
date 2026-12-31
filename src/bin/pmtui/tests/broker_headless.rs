//! `pmtui broker`: the spawn broker with no dashboard.

use super::spawn_broker::{Broker, args, broker};

const REQ: &str = "5f0c3a1e-9b7d-4c2a-8e6f-1a2b3c4d5e6f";
use super::spawn_jobs::{app_for, fixture, rows};
use super::*;
use crate::broker_loop::Stopped;
use agent_manager::registry::LaunchKind;
use agent_manager::spawn::ReceiptState;
use std::cell::Cell;

fn headless(registry: &Path, pane: &FakePane) -> App {
    let mut app = App::headless(registry.to_path_buf(), "pmtui-headless-test".into());
    app.agent_tmux = Box::new(pane.clone());
    app
}

/// Run the broker loop for `frames` frames of a clock that moves only when the loop pauses.
fn run_frames(app: &mut App, frames: u32) {
    assert_eq!(run_frames_draining(app, frames, false), Stopped::Asked);
}

/// [`run_frames`] with `--drain`, answering why the loop stopped.
fn run_frames_draining(app: &mut App, frames: u32, drain: bool) -> Stopped {
    let now = Cell::new(0u128);
    let mut left = frames;
    broker_loop::run(app, &|| now.get(), drain, &mut |gap| {
        now.set(now.get() + gap.as_millis());
        left -= 1;
        left > 0
    })
}

#[test]
fn a_headless_host_is_the_broker_only_while_it_holds_the_lease() {
    let fx = broker();
    let mut first = headless(&fx.registry, &fx.pane);
    let mut second = headless(&fx.registry, &fx.pane);
    assert!(first.dashboard_owner_nonce.is_none());
    assert!(!first.is_spawn_broker(), "no lease yet");

    first.step_spawns();
    second.step_spawns();

    assert!(first.is_spawn_broker());
    assert!(!second.is_spawn_broker(), "one broker per registry");
    let log = std::fs::read_to_string(&second.status_log).unwrap();
    assert!(log.contains("`pmtui broker`) is brokering"), "{log}");
}

#[test]
fn the_broker_loop_discovers_a_request_and_starts_its_child() {
    let fx: Broker = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    app.step_spawns();
    fx.publish(REQ, args("do it"));

    // Discovery is `refresh`'s, so nothing may happen before the first refresh interval.
    run_frames(&mut app, 3);
    assert_eq!(fx.state(REQ), None);
    run_frames(&mut app, 20);

    assert!(
        !matches!(fx.state(REQ), None | Some(ReceiptState::Claimed)),
        "{:?}",
        fx.state(REQ)
    );
    assert_eq!(Registry::load(&fx.registry).unwrap().projects.len(), 2);
}

#[test]
fn the_broker_loop_writes_its_status_to_the_shared_log() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    app.status = "spawn: said by the broker".into();

    run_frames(&mut app, 8);

    let log = std::fs::read_to_string(&app.status_log).unwrap();
    assert!(log.contains("said by the broker"), "{log}");
}

#[test]
fn removing_a_job_is_refused_while_another_process_brokers() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let _other = agent_manager::lease::try_acquire(&agent_manager::lease::spawn_broker_lock_path(
        &fx.registry,
    ))
    .unwrap()
    .expect("free lease");
    let mut app = app_for(&fx, FakePane::default());

    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    assert!(rows(&fx).contains(&"kid".to_string()), "the row stays");
    assert!(
        app.status.contains("does not hold the spawn-broker lock"),
        "{}",
        app.status
    );
    assert!(status_is_failure(&app.status), "{}", app.status);
}

#[test]
fn removing_a_chat_child_that_is_not_a_job_needs_no_broker_lease() {
    let fx = fixture(LaunchKind::Chat, "", None, None);
    let _other = agent_manager::lease::try_acquire(&agent_manager::lease::spawn_broker_lock_path(
        &fx.registry,
    ))
    .unwrap()
    .expect("free lease");
    let mut app = app_for(&fx, FakePane::default());

    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    assert!(!rows(&fx).contains(&"kid".to_string()), "{}", app.status);
}

#[test]
fn the_broker_command_parses_its_two_flags_and_its_help() {
    let argv = |line: &[&str]| line.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    let parsed = parse_action(&argv(&["broker", "--registry", "/r.json", "--socket", "s"]));
    assert!(matches!(
        parsed,
        Ok(Action::Broker(ref a)) if a.registry == Path::new("/r.json") && a.socket == "s"
    ));
    assert_eq!(
        parse_action(&argv(&["broker", "--help"])).ok(),
        Some(Action::BrokerHelp)
    );
    assert!(parse_action(&argv(&["broker", "--once"])).is_err());
    assert!(HELP.contains("pmtui broker"));
}

#[test]
fn dispatch_runs_a_broker_until_its_pause_says_stop_and_claims_no_dashboard() {
    let fx = broker();
    let mut waiter = crate::spawn_cli::ThreadWaiter::new();
    let mut spawn = crate::spawn_cli::SpawnDeps {
        env: &|_| None,
        clock: &SystemClock,
        waiter: &mut waiter,
    };
    let message = crate::message_cli::MessageDeps {
        env: &|_| None,
        clock: &SystemClock,
        driver: &|_| None,
        default_registry: &default_registry_path,
    };
    let registry = fx.registry.to_string_lossy().into_owned();
    let mut pauses = 0;
    let mut err = Vec::new();
    for extra in [None, Some("--help")] {
        let mut argv = vec![
            "broker",
            "--registry",
            &registry,
            "--socket",
            "pmtui-headless-test",
        ];
        argv.extend(extra);
        let argv = argv.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let code = dispatch(
            parse_action(&argv),
            &mut |_| panic!("a broker command must never open the dashboard"),
            &mut |_| {
                pauses += 1;
                let claim = acquire_dashboard(
                    &fx.registry,
                    "pmtui-headless-test",
                    &mut |_| panic!("a broker must leave the dashboard unclaimed"),
                    &mut |_, _, _| panic!("a broker must leave the dashboard unclaimed"),
                )
                .unwrap();
                assert!(claim.ownership.is_some());
                false
            },
            &mut spawn,
            &message,
            &mut Vec::new(),
            &mut err,
        )
        .unwrap();
        assert_eq!(code, 0);
    }

    assert_eq!(pauses, 1, "help runs no loop");
    assert!(String::from_utf8(err).unwrap().contains("pmtui broker"));
}

#[test]
fn a_headless_host_has_no_singleton_no_pmd_and_no_remote_host() {
    let fx = broker();
    let app = headless(&fx.registry, &fx.pane);

    assert!(app.brokers_without_ui);
    assert!(app.dashboard_owner_nonce.is_none());
    assert!(app.spawned_pmd.borrow().is_empty());
    assert!(app.remote.hosts().is_empty());
}

#[test]
fn a_headless_host_sends_no_terminal_notification() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    let capture = CaptureNotifier::default();
    app.notifier = Box::new(capture.clone());
    app.refresh();

    let paths = ProjectPaths::for_session(fx.registry.with_file_name("service"), "service");
    std::fs::create_dir_all(paths.needs_you().parent().unwrap()).unwrap();
    std::fs::write(
        paths.needs_you(),
        r#"{"seq":1,"state":"blocked","status":"stuck","next_step":"n"}"#,
    )
    .unwrap();
    app.refresh();

    assert_eq!(app.projects[0].posture, Posture::NeedsYou, "newly needy");
    assert!(capture.sent().is_empty(), "{:?}", capture.sent());
}

#[test]
fn the_production_pause_sleeps_and_never_stops_the_loop() {
    let before = std::time::Instant::now();
    assert!(broker_loop::sleep(std::time::Duration::from_millis(2)));
    assert!(before.elapsed().as_millis() >= 2);
}

/// `--drain` stops on an EMPTY registry, and only after a refresh has had the chance to find work.
/// Without that wait a drain started the instant pmd published would exit before discovery ran.
#[test]
fn a_drain_stops_when_nothing_is_outstanding() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);

    assert_eq!(
        run_frames_draining(&mut app, 2, true),
        Stopped::Asked,
        "no refresh has run yet, so nothing has been proven about absence"
    );
    assert_eq!(run_frames_draining(&mut app, 40, true), Stopped::Drained);
}

/// A published request is debt until its child is answered, so a drain keeps going through the
/// claim and the launch. An exit in that window loses the run: the claim is already written.
#[test]
fn a_drain_keeps_running_until_the_request_it_found_is_answered() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    fx.publish(REQ, args("do it"));

    assert_eq!(
        run_frames_draining(&mut app, 12, true),
        Stopped::Asked,
        "it must not call a claimed-but-unlaunched request finished"
    );
    let why = app.broker_debt().why().unwrap_or_default().to_string();
    assert!(!why.is_empty(), "the reason is on the status for a person");
    assert!(app.status.starts_with("draining: "), "{}", app.status);
}

/// CONTENTION IS NOT DRAINAGE, and it is not a failure either. Whoever holds the lease is doing
/// the work, so a second drain leaves rather than holding a second idle program open. pmd's
/// launcher re-reads the requests directory, which is what recovers the holder exiting first.
#[test]
fn a_drain_stops_at_once_when_another_process_holds_the_lease() {
    let fx = broker();
    let _held = acquire_free_lease(&agent_manager::lease::spawn_broker_lock_path(&fx.registry))
        .expect("the lock is free in a fresh fixture");
    let mut app = headless(&fx.registry, &fx.pane);
    fx.publish(REQ, args("do it"));

    assert_eq!(run_frames_draining(&mut app, 50, true), Stopped::Contended);
    assert_eq!(fx.state(REQ), None, "and it claimed nothing on the way out");
}

/// A BROKER WITHOUT `--drain` IS UNCHANGED. It keeps running with nothing to do, because a
/// dashboard's broker is not supposed to end when the queue empties.
#[test]
fn a_broker_without_drain_does_not_stop_when_the_queue_is_empty() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);

    assert_eq!(run_frames_draining(&mut app, 40, false), Stopped::Asked);
}

/// The two checks that CANNOT be durable: a request mid-phase and a cancel awaiting its grace live
/// in this process. A drain that exited on either would abandon work it had already begun.
#[test]
fn a_drain_owes_what_it_holds_in_memory_as_well_as_what_is_on_disk() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    app.step_spawns();
    assert_eq!(app.broker_debt(), crate::app::drain::Debt::Settled);

    app.spawn.asked_to_stop.insert("child".into(), 0);
    assert_eq!(
        app.broker_debt().why(),
        Some("1 job(s) were asked to stop"),
        "a cancel in flight is this process's to finish"
    );
    app.spawn.asked_to_stop.clear();

    // A published request becomes a queued phase on the refresh that discovers it.
    fx.publish(REQ, args("do it"));
    app.refresh();
    assert_eq!(
        app.broker_debt().why(),
        Some("1 request(s) are mid-phase"),
        "a claimed request must outrank anything the files say"
    );
}

/// Debt the FILES carry, with nothing queued in this process: a drain that read only its own
/// memory would stop while a job it had already launched was still running.
#[test]
fn a_drain_owes_a_started_job_that_only_the_registry_knows_about() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let mut app = app_for(&fx, FakePane::default());
    app.brokers_without_ui = true;
    app.step_spawns();

    assert!(app.spawn.jobs.is_empty(), "nothing is queued in memory");
    let why = app
        .broker_debt()
        .why()
        .expect("a started job is debt")
        .to_string();
    assert!(
        why.contains("is still running") || why.contains("job "),
        "{why}"
    );
}

/// Write a yield request as ANOTHER process would, since a unit test has only one.
fn ask_from_pid(registry: &std::path::Path, pid: u32, age_secs: i64) {
    use agent_manager::clock::Clock as _;
    let body = format!(
        r#"{{"requested_by_pid":{pid},"requested_at":{}}}"#,
        agent_manager::clock::SystemClock.now() - age_secs
    );
    std::fs::write(agent_manager::lease::broker_yield_path(registry), body).unwrap();
}

/// A DASHBOARD THAT CANNOT BROKER SAYS SO. Without this it waits for the whole of a scheduled
/// job's run, and `d` on that job's row is refused for the length of it.
#[test]
fn a_dashboard_that_loses_the_lease_asks_for_it_and_stops_asking_once_it_has_it() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let held = acquire_free_lease(&agent_manager::lease::spawn_broker_lock_path(&fx.registry))
        .expect("free lease");
    // `app_for` already carries a dashboard nonce, which is what makes this one a dashboard
    // rather than a headless broker.
    let mut app = app_for(&fx, FakePane::default());
    let path = agent_manager::lease::broker_yield_path(&fx.registry);

    app.step_spawns();
    assert!(path.exists(), "a dashboard that lost the lease asks for it");

    // Once it holds the lease the request is its own to withdraw: left behind, it would tell the
    // next drain to hand over to a dashboard that is already brokering.
    drop(held);
    // WAITED FOR, because `step_spawns` takes the lock with ONE `try_acquire` and a test cannot
    // retry that branch. A sibling test's fork inherits the fd just dropped here until it execs,
    // so the lock reads as held for that window and the step below silently does nothing. CI
    // failed exactly this on #252, which touches none of it.
    wait_until_free(&agent_manager::lease::spawn_broker_lock_path(&fx.registry));
    app.step_spawns();
    assert!(app.is_spawn_broker(), "it is the broker now");
    assert!(!path.exists(), "and it stopped asking");
}

/// A HEADLESS BROKER NEVER ASKS. Two drains that each asked the other to leave would take turns
/// handing over and neither would do the work.
#[test]
fn a_headless_broker_that_loses_the_lease_asks_for_nothing() {
    let fx = broker();
    let _held = acquire_free_lease(&agent_manager::lease::spawn_broker_lock_path(&fx.registry))
        .expect("free lease");
    let mut app = headless(&fx.registry, &fx.pane);

    app.step_spawns();

    assert!(!app.is_spawn_broker(), "it did not get the lease");
    assert!(
        !agent_manager::lease::broker_yield_path(&fx.registry).exists(),
        "and it asked for nothing"
    );
}

/// WHOSE REQUEST COUNTS. A live request from another process is honoured; this process's own is
/// not, and one older than the grace is not — so a dashboard that died mid-request cannot stop
/// every later drain for ever.
#[test]
fn a_hand_over_is_honoured_only_for_a_live_request_from_somebody_else() {
    let fx = broker();
    let app = headless(&fx.registry, &fx.pane);

    // Two pids that are not this process. Which of them EXISTS is deliberately irrelevant now: the
    // holder does not read the requester's liveness, and the attempt to make it do so is the
    // regression this test's last assertion records.
    const SOMEBODY_ELSE: u32 = 1;
    const ANOTHER: u32 = 4294967295;

    assert!(!app.asked_to_hand_over(), "no request at all");
    ask_from_pid(&fx.registry, std::process::id(), 0);
    assert!(!app.asked_to_hand_over(), "its own request is not a reason");
    ask_from_pid(&fx.registry, SOMEBODY_ELSE, 0);
    assert!(app.asked_to_hand_over(), "a live request from elsewhere is");
    ask_from_pid(&fx.registry, SOMEBODY_ELSE, 61);
    assert!(
        !app.asked_to_hand_over(),
        "a stale one has stopped counting"
    );
    // AN ABANDONED MARKER IS NOT TESTED HERE, AND THAT IS THE POINT. I added a `/proc` liveness
    // test for the requester and it was a regression: a CLI publishes its request and EXITS before
    // the broker samples, so handover simply stopped, and on a host with no `/proc` it stopped
    // existing at all. The asker now holds the lease request open and takes it back itself, so a
    // marker does not outlive its process in the first place.
    // → `docs/decisions.md`, "the asker waits, rather than the holder guessing who asked".
    ask_from_pid(&fx.registry, ANOTHER, 0);
    assert!(
        app.asked_to_hand_over(),
        "a FRESH request is honoured whoever wrote it — the holder does not adjudicate the asker"
    );
}

/// The drain leaves on request, AFTER the refresh that finishes a harvest — never mid-harvest and
/// never between a claim and its launch, which are the windows where letting go loses a run.
#[test]
fn a_drain_hands_the_lease_over_when_a_dashboard_asks() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    app.step_spawns();
    assert!(app.is_spawn_broker());
    // pid 1 is alive and is not us; the requester's liveness is now read.
    ask_from_pid(&fx.registry, 1, 0);

    assert_eq!(run_frames_draining(&mut app, 40, true), Stopped::HandedOver);
    assert!(
        app.status.contains("handing the broker lease"),
        "{}",
        app.status
    );
}

/// A broker WITHOUT `--drain` is a human's own process and keeps its lease: only an auto-drain
/// yields. → `docs/decisions.md`, "a drain yields the broker lease to a dashboard that wants it".
#[test]
fn a_broker_without_drain_keeps_the_lease_even_when_asked() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    app.step_spawns();
    // pid 1 is alive and is not us; the requester's liveness is now read.
    ask_from_pid(&fx.registry, 1, 0);

    assert_eq!(run_frames_draining(&mut app, 40, false), Stopped::Asked);
}

/// A REQUEST THAT CANNOT BE WRITTEN IS SAID, NOT SWALLOWED. The dashboard still runs — it simply
/// has no way to ask, so it waits like it did before the hand-over existed.
#[test]
fn a_yield_request_that_cannot_be_written_is_reported_and_not_fatal() {
    use std::os::unix::fs::PermissionsExt as _;

    let fx = fixture(LaunchKind::Job, "", None, None);
    let mut app = app_for(&fx, FakePane::default());
    let dir = fx.registry.parent().expect("the registry has a directory");
    let mut locked = std::fs::metadata(dir).unwrap().permissions();
    locked.set_mode(0o500);
    std::fs::set_permissions(dir, locked).unwrap();

    app.ask_for_the_broker_lease();

    let mut back = std::fs::metadata(dir).unwrap().permissions();
    back.set_mode(0o700);
    std::fs::set_permissions(dir, back).unwrap();
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("could not ask the broker to hand over"),
        "the refusal is on the shared log: {log}"
    );
    assert!(
        !agent_manager::lease::broker_yield_path(&fx.registry).exists(),
        "and nothing was written"
    );
}
