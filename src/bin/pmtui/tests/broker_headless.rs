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
///
/// THE REASON IS ASSERTED WITHIN A REFRESH PERIOD, NOT AT A FIXED FRAME, because the drain does not
/// own the status slot and is not supposed to. `step_spawns` writes `dashboard spawned …` between
/// refreshes and the newest true statement wins — a launch completing is newer news than "still
/// draining", and hiding it would be the worse bug. Whether the launch lands inside the first
/// twelve frames is real process timing: it did on macOS in 2 of 3 runs and never on this devbox,
/// which is the whole flake. What the drain DOES promise is that a later refresh puts the reason
/// back, so that is what this waits for.
/// → `docs/decisions.md`, "a drain does not own the status slot".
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

    // THE macOS STATE, WRITTEN DIRECTLY, so the recovery is tested on every platform instead of
    // only where the launch happens to win the slot. This is the exact line the failing macOS runs
    // showed in place of `draining: `.
    app.status = "dashboard spawned service-2 from service".into();

    // ONE REFRESH PERIOD, COUNTED FROM THE CONSTANTS. A refresh lands when the clock has advanced
    // `REFRESH_MS`, and a frame advances it by `READINESS_GAP_MS`, so this run ends ON a refresh —
    // which makes the refresh the last thing to write the status. EACH CALL STARTS A FRESH RUN with
    // its own clock at zero, so a run SHORTER than this reaches no refresh at all: two-frame steps
    // were tried here first and never rewrote the status, which looked like the product failing.
    let frames_to_a_refresh =
        (crate::event_dispatch::REFRESH_MS / crate::app::spawning::READINESS_GAP_MS) as u32 + 1;
    assert_eq!(
        run_frames_draining(&mut app, frames_to_a_refresh, true),
        Stopped::Asked,
        "it still owes the claimed request"
    );
    assert!(
        app.status.starts_with("draining: "),
        "a later refresh must put the reason back where a person will find it: {}",
        app.status
    );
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

/// Wait for the broker lease as ANOTHER process would, holding the shared lock until dropped.
///
/// A real waiter is a process; a unit test has one. The lock is what the holder reads, so taking it
/// here is the whole of what a second waiter does — no pid, no timestamp, nothing to describe.
fn a_waiter_joins(registry: &std::path::Path) -> agent_manager::lease::ProjectLease {
    agent_manager::lease::join_waiters(&agent_manager::lease::broker_waiters_path(registry))
        .expect("the waiters file opens")
        .expect("a shared lock is free when no probe holds the file")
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
    // THE DASHBOARD'S OWN WAIT, READ FROM OUTSIDE IT. `asked_to_hand_over` would see this process's
    // own shared lock, so the check has to be a probe a DIFFERENT process would make.
    let waiting_now = || {
        agent_manager::lease::is_held(&agent_manager::lease::broker_waiters_path(&fx.registry))
            .ok()
            .flatten()
            .unwrap_or(false)
    };

    app.step_spawns();
    assert!(
        waiting_now(),
        "a dashboard that lost the lease joins the waiters, and HOLDS that lock across frames \u{2014} \
         `take_broker_role` asks once per frame, so a lock taken and dropped inside one would be \
         invisible to a broker sampling between them"
    );

    // Once it holds the lease it stops waiting: still waiting, it would tell the next drain to
    // stand aside for a dashboard that is already brokering.
    drop(held);
    // WAITED FOR, because `step_spawns` takes the lock with ONE `try_acquire` and a test cannot
    // retry that branch. A sibling test's fork inherits the fd just dropped here until it execs,
    // so the lock reads as held for that window and the step below silently does nothing. CI
    // failed exactly this on #252, which touches none of it.
    wait_until_free(&agent_manager::lease::spawn_broker_lock_path(&fx.registry));
    app.step_spawns();
    assert!(app.is_spawn_broker(), "it is the broker now");
    assert!(
        app.spawn_is_not_waiting(),
        "and it stopped waiting: the dashboard's OWN state, which is what this test is about"
    );
    // THE EXTERNAL PROBE NEEDS ITS OWN WAIT, ON THE WAITERS INODE. The `wait_until_free` above
    // covers the BROKER lock, which is a different file: `pmtui-codex` reproduced a fork retaining
    // the dropped waiters fd, so the parent read `broker=true, waiting=None` and `is_held` still
    // answered `Some(true)` until the child exited. Asserting the field first and the file second
    // keeps the real claim separate from the fork window.
    wait_until_free(&agent_manager::lease::broker_waiters_path(&fx.registry));
    assert!(!waiting_now(), "and no process holds the waiters lock");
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
        !app.asked_to_hand_over(),
        "and it joined no waiters, or two drains would stand aside for each other for ever"
    );
}

/// A WAITER IS A HELD LOCK, AND NOTHING ELSE IS. The holder asks one question — "is anybody waiting
/// right now?" — and a shared lock is the only thing that answers it through both an ordinary exit
/// and a kill.
///
/// Its predecessor was a JSON marker naming a pid and a time, and all three of its failures were
/// measured by `pmtui-codex` on real processes: two waiters overwrote each other's single marker and
/// whichever gave up first cleared it for both; a `SIGKILL`ed waiter left one behind for an
/// unrelated later drain to honour; and a `/proc` check on the pid, tried in between, REGRESSED
/// because the asker had already exited — and on a host with no `/proc` handover stopped existing
/// at all.
///
/// `pmtui-codex` measured the primitive here too: a `LOCK_EX|LOCK_NB` probe acquired with no
/// waiters, blocked with two, STAYED blocked after the first exited normally, and acquired once the
/// second was `SIGKILL`ed and reaped.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
#[test]
fn a_hand_over_is_honoured_while_any_waiter_holds_its_lock() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);

    assert!(!app.asked_to_hand_over(), "nobody is waiting yet");

    let first = a_waiter_joins(&fx.registry);
    assert!(app.asked_to_hand_over(), "one waiter is enough");

    // OVERLAPPING WAITERS, which is the case one marker could not hold: both are there at once, and
    // the first leaving does not speak for the second.
    let second = a_waiter_joins(&fx.registry);
    assert!(app.asked_to_hand_over(), "two waiters, still waiting");
    drop(first);
    assert!(
        app.asked_to_hand_over(),
        "the one that left did not cancel the one that stayed"
    );

    drop(second);
    // WAITED FOR, for the reason `a_dashboard_that_loses_the_lease_...` documents: a sibling test's
    // fork inherits the fd just dropped here until it execs, so the lock reads as held for that
    // window. Measured — this assertion passed alone and failed under the full suite.
    wait_until_free(&agent_manager::lease::broker_waiters_path(&fx.registry));
    assert!(
        !app.asked_to_hand_over(),
        "and with the last waiter gone there is nobody to hand over to"
    );
}

/// THE FILE IS PERMANENT AND THE LOCK IS NOT, so an ended wait leaves no claim behind — the
/// abandoned-marker case, answered by construction rather than by a cleanup step that a `SIGKILL`
/// can skip.
#[test]
fn a_waiter_that_is_gone_leaves_nothing_a_later_broker_would_honour() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    let waiter = a_waiter_joins(&fx.registry);
    let path = agent_manager::lease::broker_waiters_path(&fx.registry);
    assert!(app.asked_to_hand_over());

    drop(waiter);
    wait_until_free(&path);

    assert!(
        path.exists(),
        "the file stays, so no read-then-unlink pair can remove another waiter's claim"
    );
    assert!(
        !app.asked_to_hand_over(),
        "but a file nobody holds is nobody waiting"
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
    let _waiter = a_waiter_joins(&fx.registry);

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
    let _waiter = a_waiter_joins(&fx.registry);

    assert_eq!(run_frames_draining(&mut app, 40, false), Stopped::Asked);
}

/// A LOCK THAT CANNOT BE OPENED IS SAID, NOT SWALLOWED. The dashboard still runs — it simply has no
/// way to join the waiters, so it waits like it did before the hand-over existed.
#[test]
fn a_waiters_lock_that_cannot_be_opened_is_reported_and_not_fatal() {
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
        log.contains("could not join the waiters"),
        "the failure is on the shared log: {log}"
    );
    assert!(
        !agent_manager::lease::broker_waiters_path(&fx.registry).exists(),
        "and nothing was created"
    );
}

/// A CONTENDED JOIN IS NOT A FAILURE FOR A DASHBOARD EITHER. `is_held` holds the waiters file
/// exclusively for the microseconds of its test, so a dashboard's join can lose that race — and
/// unlike the CLI, which must retry inside its own deadline, a dashboard simply asks again on the
/// next frame. What it must NOT do is report a fault or record a lock it never took.
/// → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
#[test]
fn a_dashboard_whose_join_is_contended_records_nothing_and_says_nothing() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let mut app = app_for(&fx, FakePane::default());
    // Held EXCLUSIVELY by "another process", so every shared join answers `None`.
    let _blocked = acquire_free_lease(&agent_manager::lease::broker_waiters_path(&fx.registry))
        .expect("the waiters file is free to hold");

    app.ask_for_the_broker_lease();

    assert!(
        app.spawn_is_not_waiting(),
        "it records no lock it did not take"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        !log.contains("could not join the waiters"),
        "and losing a race is not a fault to report: {log}"
    );
}

/// A PROBE THAT CANNOT RUN KEEPS THE LEASE, AND SAYS SO ONCE. An error here used to be discarded,
/// which `pmtui-codex` reached with the waiters path as a directory: a holder that silently never
/// hands over looks exactly like one nobody asked. Keeping the lease is still the right answer —
/// a probe that cannot run proves nothing — but the reason has to reach a person.
#[test]
fn a_waiters_probe_that_cannot_run_keeps_the_lease_and_is_reported() {
    let fx = broker();
    let mut app = headless(&fx.registry, &fx.pane);
    // UNREADABLE, not a directory: `OpenOptions::read` SUCCEEDS on a directory on Linux and `flock`
    // accepts the fd, so that route answers `Ok` and never reaches this arm. A mode-000 file is the
    // error any non-root process can produce on demand.
    use std::os::unix::fs::PermissionsExt as _;
    let waiters = agent_manager::lease::broker_waiters_path(&fx.registry);
    std::fs::write(&waiters, b"").unwrap();
    let mut mode = std::fs::metadata(&waiters).unwrap().permissions();
    mode.set_mode(0o000);
    std::fs::set_permissions(&waiters, mode).unwrap();

    assert!(
        !app.asked_to_hand_over(),
        "an unprobeable waiters file is not somebody waiting, so the lease stays"
    );

    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("could not check whether anybody is waiting"),
        "and the reason is on the shared log: {log}"
    );
}

/// A REPLACEMENT THAT WILL NOT EXEC IS NOT RETRIED EVERY FRAME — AND NOTHING ELSE IS DELAYED.
///
/// `refresh_or_log` returns only on failure and writes TWO lines each time, so at the frame cadence
/// a broken replacement floods the log: `pmtui-codex` measured 18 attempts, and so 36 lines, in one
/// failed-exec drain, landing in `pmd.log` for a pmd-launched broker.
///
/// The delay is ONLY for that case. Making the cheap case wait `REFRESH_MS` was the first version
/// and was a regression: phases advance at `READINESS_GAP_MS`, five times faster, so a replacement
/// arriving in that gap got `Staged` at +120ms and `Launching` at +440ms on the OLD inode.
///
/// This is the decision, not the plumbing — whether an exec failed depends on this process's own
/// binary being replaced, which a test runner cannot do to itself, and one attempt is already
/// covered in `selfexec/tests.rs`.
/// → `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
#[test]
fn a_failed_refresh_backs_off_and_an_unchanged_one_is_eligible_next_frame() {
    use crate::broker_loop::next_refresh_attempt_after;

    let unchanged = next_refresh_attempt_after(1_000, false);
    let failed = next_refresh_attempt_after(1_000, true);

    // THE NEXT FRAME, NOT THE NEXT REFRESH. This pinned `REFRESH_MS` and so pinned a REGRESSION:
    // phases advance at `READINESS_GAP_MS`, five times faster, and `pmtui-codex` measured `Staged`
    // at +120ms and `Launching` at +440ms running on the OLD inode inside that delay — the very
    // stale-code staging the frame-top check exists to prevent.
    assert_eq!(
        unchanged, 1_000,
        "an unchanged check is one metadata lookup and must not delay the next one"
    );
    assert!(
        failed >= 1_000 + 60_000,
        "a failed exec waits at least a minute, not a frame: {failed}"
    );
    // AND IT IS A DELAY, NOT A GIVE-UP: the same inode is retried, so a replacement that arrived
    // without its exec bit is picked up once somebody fixes it.
    assert!(
        failed < 1_000 + 10 * 60_000,
        "a delay rather than an abandonment: {failed}"
    );
}
