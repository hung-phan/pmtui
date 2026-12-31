//! THE HUMAN-FACING VERBS ON A SCHEDULED JOB, whose terminal is on the tmux server pmtui owns for
//! jobs ([`scheduler::job_socket`]) rather than on the agent server.
//!
//! The broker's own paths already resolve a driver from the row's endpoint. These three did not:
//! `d` read the socket difference as "another pmtui owns that server" and refused, and Enter read a
//! live pane as absent — which that key treats as permission to START an interactive agent in the
//! job's own checkout.
//! → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done signal is
//! not evidence".

use super::session::RecordingHandoff;
use super::spawn_jobs::{app_for, fixture, rows};
use super::*;
use agent_manager::registry::{LaunchKind, LaunchRecord, LaunchState, ProjectEntry, Registry};
use agent_manager::scheduler;

/// Turn the fixture's `kid` into a SCHEDULED job: no parent, and launched on the scheduler's own
/// server. Returns that socket.
fn make_scheduled(registry: &Path) -> String {
    let socket = scheduler::job_socket(registry);
    Registry::update(registry, |reg| {
        if let Some(row) = reg.projects.iter_mut().find(|row| row.id == "kid") {
            row.spawned_by = None;
            if let Some(launch) = row.launch.as_mut() {
                launch.socket = Some(socket.clone());
            }
        }
    })
    .unwrap();
    socket
}

/// A row with `launch`, as the registry holds one.
fn row_with(launch: Option<LaunchRecord>, parent: Option<&str>) -> ProjectEntry {
    ProjectEntry {
        instance_id: None,
        id: "kid".into(),
        display_name: None,
        root: PathBuf::from("/tmp/kid"),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: parent.map(str::to_string),
        launch,
        conversation_id: None,
        cadence_s: None,
    }
}

fn launch_on(socket: &str, kind: LaunchKind) -> LaunchRecord {
    LaunchRecord {
        request_id: "r".into(),
        args_hash: "h".into(),
        state: LaunchState::Started,
        outcome: None,
        socket: Some(socket.to_string()),
        server: Some(crate::tests::FAKE_SERVER.into()),
        kind,
        branch: None,
        base_commit: None,
        land_target: None,
    }
}

/// ONLY A SCHEDULED JOB GETS A DRIVER OF ITS OWN. Every other row is on the agent server, which
/// `agent_tmux` already answers for — so each of these must stay `None`, or an ordinary child's `d`
/// would stop comparing its socket against this process's own.
#[test]
fn a_driver_of_its_own_is_only_ever_for_a_scheduled_job() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, _root) = reg_with_agent_loop(dir.path(), "bot");
    let app = pane_app(&reg_path, FakePane::default());
    let elsewhere = "pm-sched-elsewhere";

    assert!(
        app.scheduled_job_server(&row_with(Some(launch_on(elsewhere, LaunchKind::Job)), None))
            .is_some(),
        "a job with no parent, on a server that is not this dashboard's"
    );

    for (why, row) in [
        ("no launch at all, so it is a person's own session", {
            row_with(None, None)
        }),
        (
            "an agent's child: its parent's terminal keeps that server answering",
            row_with(Some(launch_on(elsewhere, LaunchKind::Job)), Some("parent")),
        ),
        (
            "a chat child is not a job",
            row_with(Some(launch_on(elsewhere, LaunchKind::Chat)), None),
        ),
        ("a launch that records no server", {
            let mut launch = launch_on(elsewhere, LaunchKind::Job);
            launch.socket = None;
            row_with(Some(launch), None)
        }),
        (
            "and a row already on the agent server, which `agent_tmux` answers for",
            row_with(Some(launch_on(&app.socket, LaunchKind::Job)), None),
        ),
    ] {
        assert!(app.scheduled_job_server(&row).is_none(), "{why}");
    }
}

/// `d` KILLS ON THE SCHEDULER'S SERVER. Before this it refused outright, naming a server it said
/// another pmtui would have to remove the row from — and no pmtui runs on that one.
#[test]
fn d_reaches_the_scheduler_server_and_the_kill_lands_there() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let socket = make_scheduled(&fx.registry);
    let server = FakePane::live(&fx.child_session, "working").on_socket(&socket);
    let handle = server.clone();
    // The agent server holds NOTHING of this row's, exactly as the real one does not.
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(move |_| Box::new(handle.clone()));

    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    assert!(!rows(&fx).contains(&"kid".to_string()), "{}", app.status);
    assert_eq!(
        server.terminated(),
        std::slice::from_ref(&fx.child_session),
        "the kill went to the server the row names: {}",
        app.status
    );
}

/// ENTER ATTACHES IT. The liveness probe has to ask the scheduler's server; asked of the agent
/// server the pane reads absent, and `request_attach` turns that absence into a fresh interactive
/// agent in the job's checkout.
#[test]
fn enter_on_a_running_scheduled_job_queues_an_attach_rather_than_a_second_agent() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    Registry::update(&reg_path, |reg| {
        if let Some(row) = reg.projects.iter_mut().find(|row| row.id == "bot") {
            row.launch = Some(launch_on(
                &scheduler::job_socket(&reg_path),
                LaunchKind::Job,
            ));
        }
    })
    .unwrap();
    let session = session_name("bot", &root);
    let server = FakePane::live(&session, "working");
    let handle = server.clone();
    let mut app = pane_app(&reg_path, FakePane::default());
    app.driver_for_socket = Box::new(move |_| Box::new(handle.clone()));

    app.request_attach();

    assert_eq!(
        app.pending_attach_loop.as_ref().map(|(_, s)| s.as_str()),
        Some(session.as_str()),
        "{}",
        app.status
    );
    assert!(
        app.pending_chat.is_none() && app.pending_create_chat.is_none(),
        "and nothing started a second agent in the job's folder"
    );
}

/// AND THE ROW SAYS IT IS RUNNING. `refresh` asked the agent server about every local row, which
/// answers a calm "no such session" for a pane on the scheduler's server — so a scheduled job in
/// `sleep 300` drew `offline` under a header counting it idle, while `d` on the same frame warned
/// the agent was live. Measured on a laptop, 37 seconds of it.
#[test]
fn a_running_scheduled_job_reads_live_rather_than_offline() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let socket = scheduler::job_socket(&reg_path);
    Registry::update(&reg_path, |reg| {
        if let Some(row) = reg.projects.iter_mut().find(|row| row.id == "bot") {
            row.launch = Some(launch_on(&socket, LaunchKind::Job));
        }
    })
    .unwrap();
    let session = session_name("bot", &root);
    let handle = FakePane::live(&session, "working").on_socket(&socket);
    let mut app = pane_app(&reg_path, FakePane::default());
    app.driver_for_socket = Box::new(move |_| Box::new(handle.clone()));

    app.refresh();

    let view = app
        .projects
        .iter()
        .find(|v| v.id == "bot")
        .expect("the row is still listed");
    assert!(view.session_live, "{}", app.status);
}

/// AND THE ATTACH ITSELF GOES THERE TOO, on the socket the row names rather than the dashboard's.
/// The probe and the attach are a frame apart, so asking two different servers would find a live
/// pane and then attach to nothing.
#[test]
fn the_queued_attach_hands_the_terminal_to_the_scheduler_server() {
    let dir = tempfile::tempdir().unwrap();
    let (reg_path, root) = reg_with_agent_loop(dir.path(), "bot");
    let socket = scheduler::job_socket(&reg_path);
    Registry::update(&reg_path, |reg| {
        if let Some(row) = reg.projects.iter_mut().find(|row| row.id == "bot") {
            row.launch = Some(launch_on(&socket, LaunchKind::Job));
        }
    })
    .unwrap();
    let session = session_name("bot", &root);
    let server = FakePane::live(&session, "working").on_socket(&socket);
    let handle = server.clone();
    let agent = FakePane::default();
    let mut app = pane_app(&reg_path, agent.clone());
    app.driver_for_socket = Box::new(move |_| Box::new(handle.clone()));
    app.pending_attach_loop = Some(("bot".into(), session.clone()));

    let mut handoff = RecordingHandoff::default();
    drain_terminal_requests(&mut app, &mut handoff, "true");

    assert_eq!(server.foreground_attaches(), std::slice::from_ref(&session));
    assert!(
        agent.foreground_attaches().is_empty(),
        "and never the agent server"
    );
    assert_eq!(handoff.events, ["suspend", "restore"]);
}
