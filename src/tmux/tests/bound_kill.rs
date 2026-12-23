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
        classify_bound_kill(
            true,
            "pmbound\npmkilled\n",
            "",
            "2647570:1798013812",
            "pm-live"
        ),
        Killed::Confirmed
    );
}

/// CASE 1, verbatim and twice measured on two machines: a wrong `start_time` exits **0** with the
/// target still ALIVE. The exit code is therefore not the answer, which is the whole reason the
/// marker is — a kill that reads rc 0 alone would report a confirmed kill of a pane it never
/// touched, on a server that was never this launch's.
#[test]
fn rc_zero_without_the_marker_is_not_a_kill() {
    let got = classify_bound_kill(true, "pmmismatch\n", "", "2647570:1798013812", "pm-live");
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
            "2647570:1798013812",
            "nosuch"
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
    let got = classify_bound_kill(false, "", stderr, "2647570:1798013812", "pm-live");
    let Killed::Unconfirmed { detail } = got else {
        panic!("nothing answered, so nothing was killed, got {got:?}");
    };
    assert!(
        detail.contains("error connecting to"),
        "and it keeps what tmux said: {detail}"
    );
}

/// THE GAP `pmtui-codex` FOUND IN THE FIRST VERSION, and the reason absence must name its target
/// here too: the expected server answered — `BOUND` proves that much — but the sequence stopped for
/// a reason that is NOT this session's absence. Reading that as `AlreadyGone` would satisfy
/// `kill_is_settled` and let `drop_row` delete a row's files on an ambiguous reply. Binding the kill
/// adds evidence; it must not license a weaker reading than the unbound path, which has required
/// `can't find session` AND the name since `real.rs:1049`.
#[test]
fn a_bound_reply_that_names_no_absence_is_unconfirmed() {
    let got = classify_bound_kill(
        false,
        "pmbound\n",
        "some other tmux failure",
        "2647570:1798013812",
        "pm-live",
    );
    let Killed::Unconfirmed { detail } = got else {
        panic!("who answered is not whether it was gone, got {got:?}");
    };
    assert!(
        detail.contains("neither a kill nor an absence") && detail.contains("pm-live"),
        "and it names the target it could not settle: {detail}"
    );
}

/// AND AN ABSENCE THAT NAMES A DIFFERENT SESSION IS NOT THIS ONE'S. tmux puts the socket PATHNAME in
/// its diagnostics, so a bare substring would let an unrelated path or a neighbour's name settle this
/// kill. The unbound path learned this from a measurement; the bound path inherits the rule.
#[test]
fn an_absence_naming_another_session_does_not_settle_this_kill() {
    let got = classify_bound_kill(
        false,
        "pmbound\n",
        "can't find session: somebody-else",
        "2647570:1798013812",
        "pm-live",
    );
    assert!(
        matches!(got, Killed::Unconfirmed { .. }),
        "another session's absence is not this one's, got {got:?}"
    );
}

/// THE LIVE-BUT-EMPTY EXPECTED SERVER, pinned in the unit suite as well as the real-tmux one. A
/// server holding no sessions answers the kill `no current target`, naming nothing — and on the
/// BOUND path the marker has already attributed that reply to the expected server, so it is this
/// launch's absence. The unbound path cannot accept the same wording without a listing, because
/// nothing there says whose server said it. `a_live_but_empty_server_is_not_a_failed_kill` in
/// `tests/integration/driver.rs` is the measurement; this is the regression guard, and it caught
/// a first version of the absence rule that was too strict to allow it.
#[test]
fn an_empty_expected_server_is_this_launchs_absence() {
    assert_eq!(
        classify_bound_kill(
            false,
            "pmbound\n",
            "no current target",
            "2647570:1798013812",
            "pm-live"
        ),
        Killed::AlreadyGone
    );
}

/// A PREFIX IS NOT A NAME. `pmtui-codex` re-reviewed the substring version and pointed out that the
/// wrong-name control above uses names that do not overlap, so it could not catch this: with
/// `contains`, a kill of `pm-live` accepted an absence reported for `pm-live-old`. tmux prints the
/// name it could not find, so the whole line is the only honest comparison.
#[test]
fn an_absence_for_a_longer_name_is_not_this_sessions_absence() {
    let got = classify_bound_kill(
        false,
        "pmbound\n",
        "can't find session: pm-live-old",
        "2647570:1798013812",
        "pm-live",
    );
    assert!(
        matches!(got, Killed::Unconfirmed { .. }),
        "pm-live-old's absence says nothing about pm-live, got {got:?}"
    );
}

/// AND A SUCCESS THAT DID NOT KILL IS NOT AN ABSENCE EITHER. Both accepted wordings are FAILURE
/// diagnostics, so `ok` must be false for either to mean the session was not there. The substring
/// version accepted `no current target` even in a successful response that never printed `KILLED`,
/// which is a reply proving nothing at all. Raised by `pmtui-codex` on the re-review.
#[test]
fn a_successful_reply_without_the_marker_is_never_an_absence() {
    let got = classify_bound_kill(
        true,
        "pmbound\n",
        "no current target",
        "2647570:1798013812",
        "pm-live",
    );
    assert!(
        matches!(got, Killed::Unconfirmed { .. }),
        "rc 0 with no KILLED proves nothing, got {got:?}"
    );
}

/// AND THE DIAGNOSTIC MUST BE THE WHOLE LINE. A longer message that merely MENTIONS the wording is
/// not tmux reporting an empty server; accepting it would let any text carrying that phrase settle a
/// kill. `pmtui-codex` traced the accepted wording to upstream 3.6a `cmd-find.c` and measured the
/// exact standalone form, which is what this requires.
#[test]
fn a_diagnostic_that_merely_mentions_the_wording_is_not_an_absence() {
    let got = classify_bound_kill(
        false,
        "pmbound\n",
        "server error: no current target was configured for this client",
        "2647570:1798013812",
        "pm-live",
    );
    assert!(
        matches!(got, Killed::Unconfirmed { .. }),
        "a mention is not the diagnostic, got {got:?}"
    );
}
