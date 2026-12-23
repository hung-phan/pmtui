//! The BOUND KILL's pure parts: the `if-shell -F` condition, the name it is allowed to aim at, and
//! the reading of one response. The invocation itself cannot be proved here — only
//! `terminate_binds_the_kill_to_the_server_that_answered` (`tests/integration/driver.rs`) runs real
//! tmux — so every string below is VERBATIM from that measurement rather than invented.
//! → `docs/decisions.md`, "a kill reaches the server the probe cleared".

use crate::tmux::real::{classify_bound_kill, only_on_server, plain_name};
use crate::tmux::{Driver, Killed};

/// A DRIVER THAT CANNOT BIND HAS NOT PROVED A KILL. The trait default refuses an expectation rather
/// than delegating, so a double that forgets to model the bound form cannot report a confirmed kill
/// of a pane nothing identified — and `None`, which is what a row with no recorded incarnation
/// passes, still gets the plain `terminate` that row always had. `FakeDriver` deliberately keeps
/// both defaults: "this driver cannot bind" is the truth about it.
#[test]
fn a_driver_that_cannot_bind_refuses_the_expectation_and_passes_none_through() {
    let driver = crate::tmux::fake::FakeDriver::default();
    driver.set_alive("pm-fake-target", true);

    let answer = driver
        .terminate_bound("pm-fake-target", Some("1234:5678"))
        .expect("a refusal, not an error");
    assert!(
        !answer.kill_is_settled(),
        "nothing bound, so nothing proved: {answer:?}"
    );
    assert!(
        driver.is_alive("pm-fake-target").unwrap(),
        "and the session was NOT killed"
    );
    driver
        .request_stop_bound("pm-fake-target", Some("1234:5678"))
        .expect_err("the signal refuses it too");

    assert_eq!(
        driver
            .terminate_bound("pm-fake-target", None)
            .expect("the unbound path"),
        Killed::Confirmed
    );
    driver
        .request_stop_bound("pm-fake-target", None)
        .expect("and the unbound stop");
}

/// Measured on 3.6a (server pid 2647570): the condition tmux accepts, and the only shape this
/// builds. Both halves are present, because a pid alone is defeated by pid reuse.
#[test]
fn the_condition_tests_both_the_pid_and_the_start_time() {
    assert_eq!(
        only_on_server("2647570:1798013812").as_deref(),
        Some("#{&&:#{==:#{pid},2647570},#{==:#{start_time},1798013812}}")
    );
}

/// AN IDENTITY THAT IS NOT TWO NUMBERS IS NOT BOUND TO ANYTHING. This string is interpolated into a
/// tmux FORMAT, so an unvalidated one could rewrite the very test it is supposed to be bound by —
/// and `ID:1234:` with an empty start time is a real reading from a tmux that does not populate it.
#[test]
fn an_identity_that_is_not_two_numbers_builds_no_condition() {
    for junk in [
        "1234:",
        ":1798013812",
        "1234",
        "",
        "1234:#{==:#{pid},1}",
        "pid:start",
        "-1:2",
    ] {
        assert!(
            only_on_server(junk).is_none(),
            "{junk:?} must not become a condition"
        );
    }
}

/// The branches are parsed by TMUX, not by a shell, so a name carrying a `;` or a quote would
/// re-split the branch and aim the kill somewhere else. `session_name` only ever produces the
/// accepted set.
#[test]
fn only_a_plain_session_name_may_be_embedded_in_a_branch() {
    assert!(plain_name(&crate::tmux::session_name(
        "alpha",
        std::path::Path::new("/tmp/proj")
    )));
    assert!(plain_name("pm-a_b-1234abcd-job-7"));
    for hostile in ["", "a b", "a;kill-server", "a'b", "pm-x:y", "a#{pid}"] {
        assert!(!plain_name(hostile), "{hostile:?} must be refused");
    }
}

/// CASE 3 AND CASE 5, verbatim: the correct pair with the target present answers rc 0 with BOTH
/// markers, whether or not the target was the server's last session.
#[test]
fn a_kill_needs_rc_zero_and_the_positive_marker() {
    assert_eq!(
        classify_bound_kill(true, "pmbound\npmkilled\n", "", "2647570:1798013812"),
        Killed::Confirmed
    );
}

/// CASE 1, verbatim and twice measured on two machines: a wrong `start_time` exits **0** with the
/// target still ALIVE. The exit code is therefore not the answer, which is the whole reason the
/// marker is — a kill that reads rc 0 alone would report a confirmed kill of a pane it never
/// touched, on a server that was never this launch's.
#[test]
fn rc_zero_without_the_marker_is_not_a_kill() {
    let got = classify_bound_kill(true, "pmmismatch\n", "", "2647570:1798013812");
    let Killed::Unconfirmed { detail } = got else {
        panic!("a mismatch proves no kill, got {got:?}");
    };
    assert!(
        detail.contains("another tmux server") && detail.contains("2647570:1798013812"),
        "and it says whose kill was refused: {detail}"
    );
}

/// CASE 2, verbatim: the correct pair with an absent target exits 1 with the BOUND marker and no
/// `pmkilled`, and tmux names the session on stderr. The expected server itself reported the
/// absence, in the SAME connection that proved its identity — so this is this launch's own absence
/// rather than a stranger's `AlreadyGone`, which is the thing a second listing could not tell apart.
#[test]
fn the_expected_servers_own_absence_is_already_gone() {
    assert_eq!(
        classify_bound_kill(
            false,
            "pmbound\n",
            "can't find session: nosuch",
            "2647570:1798013812"
        ),
        Killed::AlreadyGone
    );
}

/// CASE 4, verbatim: nothing answered the address at all. NO MARKER EITHER WAY, so this can never be
/// read as an absence — the detail carries tmux's own words for the log.
#[test]
fn silence_binds_to_nothing_and_proves_nothing() {
    let stderr = "error connecting to /tmp/tmux-14017018/am-bindkill-ship-dead (No such file or \
                  directory)";
    let got = classify_bound_kill(false, "", stderr, "2647570:1798013812");
    let Killed::Unconfirmed { detail } = got else {
        panic!("nothing answered, so nothing was killed, got {got:?}");
    };
    assert!(
        detail.contains("error connecting to"),
        "and it keeps what tmux said: {detail}"
    );
}
