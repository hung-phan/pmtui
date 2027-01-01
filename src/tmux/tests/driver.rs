//! Tests for the completion protocol and the trait's fail-safe defaults: what
//! `observe` reports for each (done-signal, liveness) pair, and that a driver
//! implementing only the four required methods behaves exactly as one without any
//! of the optional probes.

use anyhow::{Result, bail};
use std::path::Path;
use tempfile::tempdir;

use super::*;
use crate::tmux::fake::FakeDriver;
use crate::tmux::{Driver, ManagedEnv, Observation, StepHandle, classify_dialog, observe};

#[test]
fn observe_running_when_alive_and_no_signal() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s1");
    let d = FakeDriver::new();
    d.set_alive("s1", true);
    assert_eq!(observe(&d, &h).unwrap(), Observation::Running);
}

#[test]
fn observe_completed_when_signal_present() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s2");
    std::fs::write(&h.done_signal, "0").unwrap();
    let d = FakeDriver::new();
    d.set_alive("s2", true); // signal wins even if still "alive"
    assert_eq!(
        observe(&d, &h).unwrap(),
        Observation::Completed { exit_code: 0 }
    );
}

#[test]
fn observe_completed_reads_nonzero_exit() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s3");
    std::fs::write(&h.done_signal, "3\n").unwrap();
    let d = FakeDriver::new();
    assert_eq!(
        observe(&d, &h).unwrap(),
        Observation::Completed { exit_code: 3 }
    );
}

#[test]
fn observe_orphaned_when_dead_and_no_signal() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s4");
    let d = FakeDriver::new();
    d.set_alive("s4", false);
    assert_eq!(observe(&d, &h).unwrap(), Observation::Orphaned);
}

#[test]
fn observe_wins_race_when_signal_written_during_liveness_check() {
    // Signal absent at first read; is_alive writes it and returns false.
    // The re-read must still report Completed, not Orphaned.
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s5");
    let d = FakeDriver::new();
    d.arm_write_on_is_alive(&h.done_signal, 0);
    assert_eq!(
        observe(&d, &h).unwrap(),
        Observation::Completed { exit_code: 0 }
    );
}

#[test]
fn corrupt_signal_is_orphaned_not_error() {
    // A present-but-unparseable signal (e.g. ENOSPC half-write) must not
    // wedge the project: observe reports Orphaned, never Err.
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s6");
    std::fs::write(&h.done_signal, "not-a-number").unwrap();
    let d = FakeDriver::new();
    d.set_alive("s6", true); // even while "alive", corrupt wins as Orphaned
    assert_eq!(observe(&d, &h).unwrap(), Observation::Orphaned);
}

#[test]
fn empty_signal_is_pending_so_a_live_step_is_still_running() {
    // An empty signal is a partial write mid-rename, not completion.
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s7");
    std::fs::write(&h.done_signal, "").unwrap();
    let d = FakeDriver::new();
    d.set_alive("s7", true);
    assert_eq!(observe(&d, &h).unwrap(), Observation::Running);
}

#[test]
fn empty_signal_with_dead_session_is_orphaned() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s8");
    std::fs::write(&h.done_signal, "   ").unwrap();
    let d = FakeDriver::new();
    d.set_alive("s8", false);
    assert_eq!(observe(&d, &h).unwrap(), Observation::Orphaned);
}

#[test]
fn done_signal_io_errors_keep_the_path_context() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "unreadable");
    std::fs::create_dir(&h.done_signal).unwrap();

    let err = observe(&FakeDriver::new(), &h).unwrap_err();
    assert!(
        err.to_string()
            .contains(&h.done_signal.display().to_string()),
        "{err:#}"
    );
}

// ---- fail-safe trait defaults ---------------------------------------------

/// A `Driver` that implements ONLY the four required methods, so the DEFAULTS are
/// what get exercised. Every probe added to the trait must default toward "behave
/// exactly as a driver without it", or a third impl silently changes harness
/// behaviour — which is the invariant this pins.
struct MinimalDriver;

impl Driver for MinimalDriver {
    fn spawn_step(
        &self,
        _session: &str,
        _cwd: &Path,
        _command: &[String],
        _done_signal: &Path,
        _log: &Path,
    ) -> Result<StepHandle> {
        bail!("MinimalDriver cannot spawn")
    }
    fn is_alive(&self, _session: &str) -> Result<bool> {
        Ok(false)
    }
    fn capture_tail(&self, _session: &str, _lines: usize) -> Result<String> {
        Ok(String::new())
    }
    fn terminate(&self, _session: &str) -> Result<crate::tmux::Killed> {
        Ok(crate::tmux::Killed::AlreadyGone)
    }
}

#[test]
fn every_optional_probe_defaults_fail_safe() {
    let d = MinimalDriver;
    assert_eq!(d.capture_tail_styled("s", 10).unwrap(), "");
    d.resize_window("s", 80, 24).unwrap();
    d.set_window_size_auto("s").unwrap();
    d.clear_history("s").unwrap();
    d.ensure_detach_key();
    // NOT in a mode ⇒ send_keys does not try to cancel anything.
    assert!(
        !d.pane_in_mode("s").unwrap(),
        "pane_in_mode must default false (assume not in a mode)"
    );
    // The pre-existing defaults, asserted alongside so the pattern is visible.
    assert!(
        !d.pane_dead("s").unwrap(),
        "assume NOT dead ⇒ never escalate"
    );
    assert!(d.has_clients("s").unwrap(), "assume attached ⇒ never reap");
    assert!(
        d.session_created("s").unwrap().is_none(),
        "age unknown ⇒ never reap"
    );
    // A DRIVER THAT OWNS NO SERVER KEEPS NOTHING ANSWERING, quietly. The caller launches either
    // way, and a launch nothing attests leaves its row and its files alone — so the quiet default is
    // the conservative one. → `docs/decisions.md`, "a proven process exit does NOT authorise
    // cleanup, and the done signal is not evidence".
    d.keep_server_answering()
        .expect("no server of its own ⇒ nothing to keep, and nothing to report");
    // And the two that must refuse LOUDLY rather than silently no-op.
    assert!(d.send_keys("s", "hi").is_err(), "cannot type ⇒ Err");
    assert!(
        d.select_dialog_option("s", 0, 1).is_err(),
        "cannot send raw dialog keys ⇒ Err"
    );
    let dialog = classify_dialog(concat!(
        " Which path?\n",
        " ❯ 1. A\n",
        "   2. B\n",
        " Enter to select · Esc to cancel\n",
    ))
    .unwrap();
    assert!(
        d.verify_dialog_interactive("s", &dialog).is_err(),
        "cannot prove interactivity ⇒ Err"
    );
    assert!(
        d.select_dialog_options("s", &dialog, &[1]).is_err(),
        "cannot apply a structured selection ⇒ Err"
    );
    let refused = d
        .launch_interactive(
            "s",
            Path::new("/tmp"),
            &["x".into()],
            &ManagedEnv::default(),
        )
        .expect_err("cannot launch ⇒ Err");
    assert_eq!(
        refused.to_string(),
        "launch_interactive is not supported by this Driver (session s)"
    );
    assert!(
        !refused.proven_not_started(),
        "an unsupported driver never claims a proven outcome"
    );
    assert!(
        d.attach_interactive("s").is_err(),
        "cannot attach a foreground terminal ⇒ Err"
    );
    assert_eq!(
        d.codex_session_id("s", Path::new("/tmp")).unwrap(),
        None,
        "unknown Codex identity ⇒ never guess"
    );
    // THE DEFAULT ATTESTS NOTHING, which is the fail-safe that matters most here: `Answered` is
    // what a caller may delete, retire or finalize on, so a default that produced it would make
    // every future `Driver` authoritative BY ACCIDENT. `is_alive` returns `false` above, and the
    // default must NOT promote that to "a server answered and said no".
    //
    // PINNED HERE BECAUSE IT WAS PINNED NOWHERE. The equivalent property used to be covered for
    // `Driver::liveness`, by `the_default_liveness_never_claims_an_absence_it_cannot_prove`, and
    // that method was superseded and removed — so deleting its test would have left the property
    // untested on the API that replaced it.
    // → `docs/decisions.md`, "a socket path is an address, not a server process".
    assert_eq!(
        d.observe_server("s").unwrap(),
        crate::tmux::ServerAnswer::Unasked,
        "a driver that cannot name the server it reached must claim nothing"
    );
}

/// A REPLACEMENT SERVER LISTING THE SESSION ABSENT IS DEFINITIVE ONLY ABOUT ITSELF.
///
/// `pmtui-codex`, 2026-12-23. `is_alive` ran `tmux has-session` and answered `Ok(false)` for an
/// unreachable socket exactly as for a finished session, so `observe` called both `Orphaned`. For a
/// decider consult that abandoned a still-valid run before its deadline and counted toward the three
/// failures that latch the decider off. → `docs/decisions.md`, "silence is not an orphan".
#[test]
fn a_replacement_server_saying_absent_is_not_an_orphan() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s-replaced");
    let d = FakeDriver::new();
    d.answer_as_server("stranger:2");
    d.set_alive("s-replaced", false);

    assert_eq!(
        observe(&d, &h).unwrap(),
        Observation::CannotObserveYet,
        "a server that is not this launch's cannot report its session gone"
    );

    // AND ITS OWN SERVER STILL CAN. The guard must not make every absence unobservable, which would
    // strand the consults it exists to protect.
    let own = FakeDriver::new();
    own.set_alive("s-replaced", false);
    assert_eq!(observe(&own, &h).unwrap(), Observation::Orphaned);
}

/// AN UNVERIFIABLE IDENTITY IS NOT AN ORPHAN EITHER — neither a launch that recorded none, nor a
/// server that will not say which it is. Both retry; `None`/`None` never compares equal.
#[test]
fn an_unverifiable_identity_is_not_an_orphan() {
    let dir = tempdir().unwrap();
    let d = FakeDriver::new();
    d.set_alive("s-unknown", false);

    let mut no_launch_identity = handle(dir.path(), "s-unknown");
    no_launch_identity.server = None;
    assert_eq!(
        observe(&d, &no_launch_identity).unwrap(),
        Observation::CannotObserveYet,
        "a launch that recorded no identity has nothing to compare"
    );

    // A LIVE session is equally unverifiable, so it must not read as Running either: an identity
    // nothing can check cannot speak for this launch in EITHER direction.
    d.set_alive("s-unknown", true);
    assert_eq!(
        observe(&d, &no_launch_identity).unwrap(),
        Observation::CannotObserveYet,
        "and presence from an unverified server is not this launch's presence"
    );
}

/// AN EXIT THAT LANDS DURING THE OBSERVATION WINS IMMEDIATELY, even from a replacement server that
/// would otherwise force a retry: the wrapper's own signal is the launch's proof and outranks
/// anything a server says about it. `pmtui-codex` asked for this case by name.
#[test]
fn an_exit_written_during_a_replacement_observation_still_completes() {
    let dir = tempdir().unwrap();
    let h = handle(dir.path(), "s-race");
    let d = FakeDriver::new();
    d.answer_as_server("stranger:2");
    d.set_alive("s-race", false);
    // Fires inside the probe, which is the race this pins: the signal was not there on the first
    // read and is there on the second.
    d.arm_write_on_is_alive(&h.done_signal, 7);

    assert_eq!(
        observe(&d, &h).unwrap(),
        Observation::Completed { exit_code: 7 },
        "the wrapper's own exit outranks a stranger's silence"
    );
}

/// A DRIVER THAT CLAIMS NOTHING REPORTS NO ACTIVITY, which is the default's whole contract.
///
/// `session_activity` is additive, like `observe_server`: a driver that cannot read a server's
/// clock must answer with an EMPTY map, and a caller must read that as "no answer" rather than as
/// "no activity". The distinction is what keeps a row whose server is gone from losing the age its
/// ledger still holds.
/// → `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".
#[test]
fn a_driver_that_names_no_activity_answers_with_an_empty_map() {
    let d = FakeDriver::new();

    assert!(
        Driver::session_activity(&d).is_empty(),
        "the default must claim nothing, so absence stays distinguishable from zero"
    );
}
