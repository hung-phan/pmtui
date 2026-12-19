//! Every claude event that ends a turn appends the turn-end byte, on both launch shapes.

use std::path::Path;
use std::process::Command;

use crate::registry::Engine;
use crate::worker::{Resume, build_fork_command, build_standard_command};

const END_EVENTS: [&str; 3] = ["Stop", "Interrupt", "StopFailure"];

fn settings_of(argv: &[String]) -> serde_json::Value {
    let raw = argv
        .windows(2)
        .find(|pair| pair[0] == "--settings")
        .map(|pair| &pair[1])
        .expect("--settings present");
    serde_json::from_str(raw).expect("--settings is JSON")
}

fn command<'a>(settings: &'a serde_json::Value, event: &str) -> &'a str {
    settings["hooks"][event][0]["hooks"][0]["command"]
        .as_str()
        .unwrap_or_else(|| panic!("{event} command in {settings}"))
}

/// An Esc fires `Interrupt` and no `Stop`, so its hook must append the same byte `Stop` does.
#[test]
fn the_launch_counts_stop_interrupt_and_stop_failure_as_turn_ends() {
    let dir = tempfile::tempdir().unwrap();
    let signal = dir.path().join(".daemon/turn-complete");
    let settings = settings_of(&build_standard_command(
        Engine::Claude,
        &Resume::Continue("cid".into()),
        Some(&signal),
        None,
    ));
    for (n, event) in END_EVENTS.iter().enumerate() {
        let ok = Command::new("sh")
            .args(["-c", command(&settings, event)])
            .status()
            .unwrap()
            .success();
        assert!(ok, "{event}");
        assert_eq!(
            std::fs::read(&signal).unwrap(),
            vec![b'.'; n + 1],
            "{event}"
        );
    }
}

#[test]
fn the_fork_counts_the_same_turn_ends_beside_its_identity_hook() {
    let settings = settings_of(&build_fork_command(
        Engine::Claude,
        "source",
        Some(Path::new("/tmp/s/.daemon/turn-complete")),
        Some(Path::new("/tmp/s/.daemon/fork-id")),
        None,
    ));
    for event in END_EVENTS {
        assert!(
            command(&settings, event).contains("turn-complete"),
            "{event}"
        );
    }
    assert!(command(&settings, "SessionStart").contains("CLAUDE_CODE_SESSION_ID"));
}
