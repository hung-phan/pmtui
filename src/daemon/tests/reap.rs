//! Graceful and startup reaping over pure name filters and a scripted tmux driver.

use super::*;
use crate::daemon::reap::{orphan_loops, owned_to_reap, reap_owned_sessions, sweep_orphan_loops};
use crate::tmux::{TmuxDriver, session_name};
use std::collections::HashSet;

struct ScriptedTmux {
    _dir: tempfile::TempDir,
    driver: TmuxDriver,
    log: std::path::PathBuf,
}

impl ScriptedTmux {
    fn new(sessions: &[&str]) -> Self {
        Self::scripted(
            sessions,
            "kill-session) printf '%s\\n' \"$*\" >> '{log}' ;;",
        )
    }

    /// A tmux whose `kill-session` reaches NO SERVER: it still records the attempt, then answers
    /// `no server running`, which `terminate` classifies as `Killed::Unconfirmed`. The kill was
    /// issued and nothing was proved killed.
    fn silent_kill(sessions: &[&str]) -> Self {
        Self::scripted(
            sessions,
            "kill-session) printf '%s\\n' \"$*\" >> '{log}' ;              echo 'no server running on /tmp/tmux-0/scripted' >&2 ; exit 1 ;;",
        )
    }

    /// A tmux whose server ANSWERS and names the target absent: `can't find session: <name>`, which
    /// `terminate` classifies as `Killed::AlreadyGone`. Something ended it, but not this call.
    fn already_gone_kill(sessions: &[&str]) -> Self {
        Self::scripted(
            sessions,
            "kill-session) printf '%s\\n' \"$*\" >> '{log}' ;              echo \"can't find session: $3\" >&2 ; exit 1 ;;",
        )
    }

    fn scripted(sessions: &[&str], kill_arm: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("tmux");
        let session_list = dir.path().join("sessions");
        let log = dir.path().join("calls");
        std::fs::write(&session_list, format!("{}\n", sessions.join("\n"))).unwrap();
        std::fs::write(
            &bin,
            format!(
                r#"#!/bin/sh
set -eu
[ "${{1:-}}" = "-L" ] && shift 2
case "${{1:-}}" in
list-sessions) cat '{}' ;;
{}
*) exit 1 ;;
esac
"#,
                session_list.display(),
                kill_arm.replace("{log}", &log.display().to_string())
            ),
        )
        .unwrap();
        #[cfg(unix)]
        crate::state::test_support::make_executable(&bin);
        Self {
            driver: TmuxDriver {
                tmux: bin.to_string_lossy().into_owned(),
                socket: Some("scripted".into()),
            },
            _dir: dir,
            log,
        }
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

#[test]
fn graceful_reap_only_takes_transient_supervisor_sessions() {
    let sessions = strings(&[
        "pm-bot-abc123",
        "pmsup-bot-4",
        "pmloop-legacy-abc123",
        "pmchat-legacy-abc123",
        "some-unrelated",
    ]);
    let reap = owned_to_reap(&sessions);
    assert_eq!(reap, ["pmsup-bot-4"]);
    assert!(!reap.contains(&"pm-bot-abc123"), "pmd is only a driver");
}

#[test]
fn startup_sweep_selects_only_unmapped_unified_sessions() {
    let kept = session_name("kept", std::path::Path::new("/tmp/kept"));
    let gone = session_name("gone", std::path::Path::new("/tmp/gone"));
    let expected: HashSet<String> = [kept.clone()].into_iter().collect();
    let sessions = strings(&[
        &kept,
        &gone,
        "pmloop-legacy-xyz",
        "pmchat-legacy-xyz",
        "some-unrelated",
    ]);

    let orphans = orphan_loops(&sessions, &expected);
    assert_eq!(
        orphans,
        [gone.as_str()],
        "legacy split-session terminals require explicit operator cleanup"
    );
    assert!(!orphans.contains(&kept.as_str()));
}

#[test]
fn concrete_reapers_terminate_only_the_sessions_they_own() {
    let dir = tempfile::tempdir().unwrap();
    let transient = "pmsup-consult-1";
    let kept = session_name("kept", dir.path());
    let orphan_root = dir.path().join("orphan");
    let orphan = session_name("orphan", &orphan_root);
    let fixture = ScriptedTmux::new(&[
        transient,
        &kept,
        &orphan,
        "pmloop-legacy-1",
        "some-unrelated",
    ]);

    assert_eq!(reap_owned_sessions(&fixture.driver), 1);

    let registry = Registry {
        projects: vec![agent_loop_entry("kept", dir.path())],
    };
    assert_eq!(sweep_orphan_loops(&fixture.driver, &registry), 1);
    assert_eq!(
        fixture.calls(),
        vec![
            format!("kill-session -t ={transient}"),
            format!("kill-session -t ={orphan}"),
        ]
    );
}

/// A "REAPED" COUNT IS A CLAIM ABOUT THIS PROCESS, so a kill that proved nothing is not counted.
///
/// Both reapers filtered on `terminate(…).is_ok()`, and `Killed::Unconfirmed` is an `Ok` — nothing
/// answered at that address. The shutdown line then said "reaped N owned session(s)" for sessions it
/// never killed. `pmtui-codex` on 2026-12-23: listing moments earlier proves only that the pane
/// existed THEN, so a later silence is not evidence the kill landed.
/// → `docs/decisions.md`, "a reaped count means a kill this process made".
#[test]
fn a_kill_that_proved_nothing_is_not_counted_as_reaped() {
    let dir = tempfile::tempdir().unwrap();
    let transient = "pmsup-consult-1";
    let orphan_root = dir.path().join("orphan");
    let orphan = session_name("orphan", &orphan_root);
    let fixture = ScriptedTmux::silent_kill(&[transient, &orphan]);

    assert_eq!(
        reap_owned_sessions(&fixture.driver),
        0,
        "nothing answered, so nothing was reaped"
    );
    let registry = Registry { projects: vec![] };
    assert_eq!(
        sweep_orphan_loops(&fixture.driver, &registry),
        0,
        "and the orphan sweep makes the same claim honestly"
    );
    // THE KILLS WERE STILL ISSUED. Not counting them is a reporting change, not a decision to stop
    // trying — both reapers must still attempt every session they own.
    assert_eq!(
        fixture.calls(),
        vec![
            format!("kill-session -t ={transient}"),
            format!("kill-session -t ={orphan}"),
        ],
        "both kills were attempted"
    );

    // AND `AlreadyGone` IS NOT COUNTED EITHER, which is the half a settled-based filter would get
    // wrong. A server answering "can't find session" means something ENDED it, not that this call
    // did, and the log line claims a kill this process made. `pmtui-codex` offered counting settled
    // with a relabelled line as the alternative; this pins the choice, because mutation showed a
    // `kill_is_settled` filter passing the silent case above unnoticed.
    let answered = ScriptedTmux::already_gone_kill(&[transient]);
    assert_eq!(
        reap_owned_sessions(&answered.driver),
        0,
        "a server said it was already gone, so this call reaped nothing"
    );
    assert_eq!(
        answered.calls(),
        vec![format!("kill-session -t ={transient}")],
        "the kill was still attempted"
    );
}
