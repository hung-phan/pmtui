//! The fixture's start-time sweep of servers an earlier, KILLED run abandoned.
//!
//! Real tmux, because what is being asserted is that a server is gone — and only tmux can answer
//! that. → `docs/decisions.md`, "a killed test run cannot clean up after itself".

use std::process::Command;

use crate::pmtui_fixture::reap_abandoned_servers_once;

/// A pid that is certainly dead: a child that has already been reaped.
fn dead_pid() -> u32 {
    let mut child = Command::new("sh").arg("-c").arg("exit 0").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

fn server_is_up(socket: &str) -> bool {
    Command::new("tmux")
        .args(["-L", socket, "list-sessions"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn start_server(socket: &str) {
    let ok = Command::new("tmux")
        .args([
            "-L",
            socket,
            "new-session",
            "-d",
            "-s",
            "idle",
            "-x",
            "80",
            "-y",
            "24",
            "sleep 300",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    assert!(ok, "could not start the scratch server {socket}");
}

#[test]
#[ignore = "real tmux"]
fn the_sweep_kills_a_server_whose_owning_run_is_dead() {
    let socket = format!("am-reapchk-{}", dead_pid());
    start_server(&socket);
    assert!(server_is_up(&socket), "the scratch server did not start");

    reap_abandoned_servers_once();

    assert!(
        !server_is_up(&socket),
        "{socket} names a dead owner and the sweep left it running"
    );
}

/// THE FAILURE THIS MUST NOT HAVE. A pid that is still alive — ours — means the run that owns the
/// socket is still working, so killing its server would take down a live test. A reused pid lands
/// here too, which is why this direction is the safe one to be wrong in.
#[test]
#[ignore = "real tmux"]
fn the_sweep_spares_a_server_whose_owning_run_is_alive() {
    let socket = format!("am-reapkeep-{}", std::process::id());
    start_server(&socket);
    assert!(server_is_up(&socket), "the scratch server did not start");

    reap_abandoned_servers_once();

    let survived = server_is_up(&socket);
    let _ = Command::new("tmux")
        .args(["-L", &socket, "kill-server"])
        .status();
    assert!(
        survived,
        "{socket} names a LIVE owner and the sweep killed it anyway"
    );
}
