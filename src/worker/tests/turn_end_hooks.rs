//! Every claude event that ends a turn appends the turn-end byte, on both launch shapes, and
//! `Interrupt` is registered only for a claude that knows it.

use std::path::Path;
use std::process::Command;

use std::time::Duration;

use crate::worker::launch::{
    claude_fork_settings, claude_supports_interrupt, claude_turn_hook_settings,
    interrupt_from_probe, probe_version,
};

fn hooks(settings: &str) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(settings).expect("settings are JSON")["hooks"].clone()
}

fn command<'a>(hooks: &'a serde_json::Value, event: &str) -> &'a str {
    hooks[event][0]["hooks"][0]["command"]
        .as_str()
        .unwrap_or_else(|| panic!("{event} command in {hooks}"))
}

#[test]
fn interrupt_needs_claude_2_1_335_or_later() {
    for yes in [
        "2.1.351.2007 (Claude Code)",
        "2.1.335",
        "2.1.335 (Claude Code)",
        "3.0.0",
        "claude 2.1.351.2007 (ASBX Claude Code, channel stable)",
    ] {
        assert!(claude_supports_interrupt(yes), "{yes}");
    }
    for no in [
        "2.1.334",
        "2.1.300 (Claude Code)",
        "",
        "garbage",
        "2.1",
        "v2.1.351",
        "claude 2.1.300",
    ] {
        assert!(!claude_supports_interrupt(no), "{no:?}");
    }
}

/// An interrupt fires `Interrupt` and no `Stop`, so its hook appends the same byte `Stop` does.
#[test]
fn every_turn_end_event_appends_the_turn_end_byte() {
    let dir = tempfile::tempdir().unwrap();
    let signal = dir.path().join(".daemon/turn-complete");
    let hooks = hooks(&claude_turn_hook_settings(&signal, true));
    for (n, event) in ["Stop", "StopFailure", "Interrupt"].iter().enumerate() {
        let ok = Command::new("sh")
            .args(["-c", command(&hooks, event)])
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
fn an_older_claude_gets_no_interrupt_key() {
    let signal = Path::new("/tmp/s/.daemon/turn-complete");
    let old = hooks(&claude_turn_hook_settings(signal, false));
    command(&old, "Stop");
    command(&old, "StopFailure");
    assert!(old.get("Interrupt").is_none(), "{old}");
}

#[test]
fn the_fork_counts_the_same_turn_ends_beside_its_identity_hook() {
    let signal = Some(Path::new("/tmp/s/.daemon/turn-complete"));
    let sink = Some(Path::new("/tmp/s/.daemon/fork-id"));
    for interrupt in [true, false] {
        let hooks = hooks(&claude_fork_settings(signal, sink, interrupt));
        for event in ["Stop", "StopFailure"] {
            assert!(command(&hooks, event).contains("turn-complete"), "{event}");
        }
        assert_eq!(hooks.get("Interrupt").is_some(), interrupt, "{hooks}");
        assert!(command(&hooks, "SessionStart").contains("CLAUDE_CODE_SESSION_ID"));
    }
}

#[test]
fn the_probe_decides_interrupt_and_never_runs_under_cargo() {
    let new = || Some("claude 2.1.351.2007 (Claude Code)".to_string());
    assert!(interrupt_from_probe(false, new));
    assert!(!interrupt_from_probe(false, || Some(
        "2.1.300 (Claude Code)".into()
    )));
    assert!(!interrupt_from_probe(false, || None));
    assert!(!interrupt_from_probe(true, || panic!("probed under cargo")));
}

#[test]
fn the_version_probe_reads_stdout_and_gives_up_on_failure_or_a_hang() {
    let dir = tempfile::tempdir().unwrap();
    let stub = |name: &str, body: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        Command::new("chmod").arg("+x").arg(&path).status().unwrap();
        path.to_string_lossy().into_owned()
    };
    // A fresh script's first exec can be slow (macOS scans new executables), so only the hang
    // case uses the short bound.
    let (enough, short) = (Duration::from_secs(10), Duration::from_millis(300));
    assert_eq!(
        probe_version(&stub("ok", "echo \"2.1.351 (Claude Code)\""), enough).as_deref(),
        Some("2.1.351 (Claude Code)\n")
    );
    assert_eq!(probe_version(&stub("fails", "exit 1"), enough), None);
    assert_eq!(probe_version(&stub("hangs", "exec sleep 30"), short), None);
    assert_eq!(
        probe_version(&dir.path().join("absent").to_string_lossy(), short),
        None
    );
}
