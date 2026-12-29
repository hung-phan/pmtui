//! `pmtui broker`: the spawn broker with no dashboard.

use super::spawn_broker::{Broker, args, broker};

const REQ: &str = "5f0c3a1e-9b7d-4c2a-8e6f-1a2b3c4d5e6f";
use super::spawn_jobs::{app_for, fixture, rows};
use super::*;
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
    let now = Cell::new(0u128);
    let mut left = frames;
    broker_loop::run(app, &|| now.get(), &mut |gap| {
        now.set(now.get() + gap.as_millis());
        left -= 1;
        left > 0
    });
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

    app.remove_project(&(None, "kid".into()), &fx.child_session);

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

    app.remove_project(&(None, "kid".into()), &fx.child_session);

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
