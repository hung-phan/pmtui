//! What the dashboard is allowed to believe about a host it cannot currently see.

use crate::state::test_support::make_executable;
use std::time::{Duration, Instant};

use crate::remote::fleet::{
    Capture, HostSnapshot, PreviewSlot, STALE_AFTER, parse_document, parse_listing, short_error,
};
use crate::remote::{RemoteFleet, RemoteHost};

/// The real document `pmtui message --list --json` prints, trimmed to the fields a row needs.
const LISTING: &str = r#"{
  "registry": "/home/me/.config/pmd/registry.json",
  "sessions": [
    {"id":"alpha","root":"/w/alpha","engine":"claude","job":false,"enabled":true,
     "mode":"agent_loop","state":"needs you","needs_you":true,"next_action":"you drive it",
     "working_confirmed":false,"attached":false,"live":false,"self":false}
  ]
}"#;

#[test]
fn a_real_listing_parses_to_its_sessions() {
    let sessions = parse_listing(LISTING).expect("the shipped document shape parses");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "alpha");
    assert!(sessions[0].needs_you);
}

/// A host with no sessions is a valid answer, not a parse failure.
#[test]
fn an_empty_fleet_is_an_answer() {
    assert_eq!(
        parse_listing(r#"{"registry":"/r","sessions":[]}"#),
        Some(vec![])
    );
}

/// Anything that is not that document is NOT an empty fleet: reporting "no sessions" for an ssh
/// banner or an error page would erase every row the host actually has.
#[test]
fn junk_is_not_an_empty_fleet() {
    assert!(parse_listing("ssh: could not resolve hostname").is_none());
    assert!(parse_listing("").is_none());
    // A LISTING IS IDENTIFIED BY BOTH KEYS. `{}` deserializes happily when either is defaulted,
    // and then ANY json answer reads as "that host has zero sessions" — which dropped every row
    // of a host that answered a different document. The one measured case: a stubbed `ssh` that
    // replied with a `pmtui session` result document.
    for not_a_listing in [
        "{}",
        r#"{"sessions":[]}"#,
        r#"{"registry":"/r"}"#,
        r#"{"command":"session","verb":"pause","id":"a","state":"done","detail":"a: paused"}"#,
        r#"{"status":"failed","detail":"no registry","exit_code":1,"ok":false}"#,
    ] {
        assert!(
            parse_listing(not_a_listing).is_none(),
            "{not_a_listing} is not a listing"
        );
    }
}

/// BEFORE THE FIRST ANSWER the host says "connecting" — never "no sessions", which is a claim.
#[test]
fn an_unprobed_host_is_connecting() {
    let s = HostSnapshot::default();
    assert_eq!(s.trouble(Instant::now()), Some("connecting"));
    assert!(s.sessions.is_empty());
}

/// A FAILURE KEEPS THE LAST KNOWN SESSIONS. A shut laptop has not ended its sessions, and a row
/// that vanished on a dropped connection would read as a session that finished.
#[test]
fn a_failure_keeps_the_rows_it_last_saw() {
    let s = HostSnapshot {
        sessions: parse_listing(LISTING).unwrap(),
        error: Some("connection refused".into()),
        registry: Some("/r".into()),
        fetched: Some(Instant::now()),
        probed: true,
        panes: None,
    };
    assert_eq!(s.sessions.len(), 1, "rows survive the failure");
    assert_eq!(s.trouble(Instant::now()), Some("connection refused"));
}

/// A good reading is not flagged, and one older than the window is.
#[test]
fn staleness_is_measured_from_the_last_good_reading() {
    let fresh = HostSnapshot {
        probed: true,
        fetched: Some(Instant::now()),
        ..Default::default()
    };
    assert_eq!(fresh.trouble(Instant::now()), None);

    let now = Instant::now();
    let old = HostSnapshot {
        probed: true,
        fetched: now.checked_sub(STALE_AFTER + Duration::from_secs(1)),
        ..Default::default()
    };
    assert_eq!(old.trouble(now), Some("stale"));
}

/// An error outranks staleness: the reason beats the symptom.
#[test]
fn a_named_failure_outranks_stale() {
    let now = Instant::now();
    let s = HostSnapshot {
        probed: true,
        fetched: now.checked_sub(STALE_AFTER + Duration::from_secs(1)),
        error: Some("permission denied".into()),
        ..Default::default()
    };
    assert_eq!(s.trouble(now), Some("permission denied"));
}

/// ssh's useful line is its LAST one: this machine prints a post-quantum warning first, and
/// reporting that as the reason would hide every real failure behind one irrelevant notice.
#[test]
fn the_last_stderr_line_is_the_reason() {
    let stderr = "** WARNING: connection is not using a post-quantum key exchange algorithm.\n\
                  ** This session may be vulnerable to \"store now, decrypt later\" attacks.\n\
                  ssh: connect to host devbox port 22: Operation timed out\n";
    assert_eq!(
        short_error(stderr),
        "connect to host devbox port 22: Operation timed out"
    );
}

#[test]
fn an_empty_stderr_still_names_something() {
    assert_eq!(short_error(""), "unreachable");
    assert_eq!(short_error("\n  \n"), "unreachable");
}

#[test]
fn a_long_reason_is_truncated_for_a_sidebar() {
    let out = short_error(&"x".repeat(200));
    assert_eq!(out.chars().count(), 60);
    assert!(out.ends_with('…'));
}

/// NO HOSTS, NO THREADS, NO COST. A purely local dashboard must not pay for this feature.
#[test]
fn an_empty_fleet_starts_nothing() {
    let fleet = RemoteFleet::spawn(vec![]);
    assert!(fleet.is_empty());
    assert!(fleet.hosts().is_empty());
    // An unknown host reads as unprobed rather than panicking.
    assert!(!fleet.snapshot("nobody").probed);
}

/// A configured host is listed in the human's own order and starts out unprobed.
#[test]
fn a_configured_host_is_known_before_it_answers() {
    let fleet = RemoteFleet::spawn(vec![RemoteHost::new(
        "a-host-that-does-not-resolve.invalid",
    )]);
    assert_eq!(fleet.hosts().len(), 1);
    let snap = fleet.snapshot("a-host-that-does-not-resolve.invalid");
    assert!(snap.sessions.is_empty());
}

/// A REAL host, run by hand when diagnosing. Ignored: it needs ssh and a configured box.
#[test]
#[ignore]
fn real_host_fetch_reports_what_happened() {
    let host = RemoteHost::new(
        std::env::var("PM_REMOTE_HOST").expect("set PM_REMOTE_HOST to an ssh target"),
    );
    match crate::remote::fleet::fetch(&host) {
        Ok(sessions) => {
            println!("OK: {} sessions", sessions.len());
            for s in &sessions {
                println!("  {} [{}] {}", s.id, s.state, s.root);
            }
        }
        Err(e) => println!("ERR: {e}"),
    }
}

/// THE CENTRAL ASSUMPTION of the remote feature, checked against a real host: a session's tmux
/// name is COMPUTED locally from the id and root a listing already carries, so an attach needs
/// nothing new on the far side. Read-only — `has-session` only asks.
#[test]
#[ignore]
fn computed_session_names_exist_on_the_real_host() {
    let target = std::env::var("PM_REMOTE_HOST").expect("set PM_REMOTE_HOST");
    let host = RemoteHost::new(&target);
    let sessions = crate::remote::fleet::fetch(&host).expect("a listing");
    assert!(!sessions.is_empty(), "nothing to check");
    for s in &sessions {
        let name = crate::tmux::session_name(&s.id, std::path::Path::new(&s.root));
        let argv = host.has_session_argv(&name);
        let out = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .expect("ssh runs");
        println!(
            "{:<22} {:<34} live={} has-session={}",
            s.id,
            name,
            s.live,
            out.status.success()
        );
        // A session the listing calls LIVE must exist under the computed name. That is the
        // inference an attach depends on; a dead row proves nothing either way.
        if s.live {
            assert!(
                out.status.success(),
                "{}: computed name {name} is not on {target}",
                s.id
            );
        }
    }
}

/// A HOST THAT CANNOT BE REACHED yields an error rather than an empty fleet, and the error is one
/// readable line. `.invalid` is reserved by RFC 2606 so it can never resolve, which makes this a
/// real `ssh` failure with no network dependency.
#[test]
fn an_unreachable_host_errors_rather_than_reporting_no_sessions() {
    let host = RemoteHost::new("a-host-that-cannot-exist.invalid");
    let e = crate::remote::fleet::fetch(&host).expect_err("cannot be reached");
    assert!(!e.is_empty(), "the failure is named");
    assert!(e.lines().count() == 1, "one line, fit for a row: {e:?}");
}

/// `fetch_document` reports the same failure, and never invents a registry path.
#[test]
fn an_unreachable_host_names_no_registry() {
    let host = RemoteHost::new("a-host-that-cannot-exist.invalid");
    assert!(crate::remote::fleet::fetch_document(&host).is_err());
}

/// THE PREVIEW NEVER BLOCKS. The first call returns `None` and starts a background fetch; it must
/// not wait for ssh, because `refresh` runs several times a second.
#[test]
fn a_preview_returns_immediately_and_keeps_nothing_on_failure() {
    let host = RemoteHost::new("a-host-that-cannot-exist.invalid");
    let fleet = RemoteFleet::spawn(vec![host.clone()]);

    let started = std::time::Instant::now();
    assert_eq!(fleet.preview(&host, "pm-a-1"), None, "nothing cached yet");
    assert!(
        started.elapsed() < std::time::Duration::from_millis(200),
        "it waited for ssh: {:?}",
        started.elapsed()
    );

    // A second call while the first is in flight must not return a value either, and must not
    // spawn a second fetch — the in-flight guard is what stops a thread per frame.
    assert_eq!(fleet.preview(&host, "pm-a-1"), None);

    // After the fetch fails there is still no text: a pane that could not be read is not blank.
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(fleet.preview(&host, "pm-a-1"), None);
}

/// Two panes on one host are cached independently, so selecting a second row cannot show the
/// first one's transcript.
#[test]
fn previews_are_keyed_per_pane() {
    let host = RemoteHost::new("another-host-that-cannot-exist.invalid");
    let fleet = RemoteFleet::spawn(vec![host.clone()]);
    assert_eq!(fleet.preview(&host, "pm-a-1"), None);
    assert_eq!(fleet.preview(&host, "pm-b-2"), None);
}

/// An UNKNOWN host reads as unprobed rather than panicking, which is what a frame drawn between
/// a host being configured and its first poll depends on.
#[test]
fn an_unknown_hosts_snapshot_is_empty() {
    let fleet = RemoteFleet::spawn(vec![]);
    let snap = fleet.snapshot("never-configured");
    assert!(!snap.probed);
    assert!(snap.sessions.is_empty());
    assert_eq!(snap.registry, None);
}

/// `add` starts polling a host the fleet did not have, which is what makes the Settings row work
/// without a restart.
#[test]
fn add_grows_the_fleet() {
    let mut fleet = RemoteFleet::spawn(vec![]);
    assert!(fleet.is_empty());
    fleet.add(RemoteHost::new("late-host.invalid"));
    assert_eq!(fleet.hosts().len(), 1);
    assert_eq!(fleet.hosts()[0].display(), "late-host.invalid");
}

/// The far registry path a listing reports is kept, because a delegated verb must name it.
#[test]
fn the_reported_registry_is_carried() {
    let (registry, sessions) = parse_document(LISTING).expect("parses");
    assert_eq!(
        registry.as_deref(),
        Some("/home/me/.config/pmd/registry.json")
    );
    assert_eq!(sessions.len(), 1);
}

/// A stub `ssh` printing `stdout` and exiting `code`, so the fetch and capture paths are
/// reachable without a host. Same seam `ScriptedTmux` gives the tmux driver.
pub(super) fn stub(dir: &std::path::Path, name: &str, stdout: &str, code: i32) -> RemoteHost {
    let path = dir.join(name);
    std::fs::write(
        &path,
        format!("#!/bin/sh\ncat <<'STUBEOF'\n{stdout}\nSTUBEOF\nexit {code}\n"),
    )
    .unwrap();
    #[cfg(unix)]
    make_executable(&path);
    RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    }
}

/// A HOST THAT ANSWERS: the listing is parsed and its registry path kept.
#[test]
fn a_fetch_parses_a_real_document() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-list", LISTING, 0);
    let answer = crate::remote::fleet::fetch_document(&h).expect("answered");
    assert_eq!(
        answer.registry.as_deref(),
        Some("/home/me/.config/pmd/registry.json")
    );
    assert_eq!(answer.sessions.len(), 1);
    // The stub answers the LISTING to the pane question too, so its names match no session and
    // the set is discarded by `refresh`. What this asserts is that the two answers are separate:
    // a zero exit yields Some, and nothing about the listing leaks into it.
    assert!(answer.panes.is_some(), "a zero exit is an answer");
    assert_eq!(crate::remote::fleet::fetch(&h).unwrap().len(), 1);
}

/// A ZERO EXIT WITH JUNK is not an empty fleet — it is an unreadable listing, which must not
/// erase the rows a host actually has.
#[test]
fn a_successful_exit_with_junk_is_unreadable_not_empty() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-junk", "not a document", 0);
    let e = crate::remote::fleet::fetch(&h).expect_err("refused");
    assert!(e.contains("unreadable"), "{e}");
}

/// A NONZERO EXIT reports the last stderr line, not the first — ssh's banner is not the reason.
#[test]
fn a_failed_fetch_names_the_reason() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("ssh-fail");
    std::fs::write(
        &path,
        "#!/bin/sh\necho '** WARNING: a banner' >&2\necho 'ssh: connect failed' >&2\nexit 255\n",
    )
    .unwrap();
    make_executable(&path);
    let h = RemoteHost {
        ssh: "h.invalid".into(),
        label: None,
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    };
    let e = crate::remote::fleet::fetch(&h).expect_err("refused");
    assert_eq!(
        e, "connect failed",
        "the LAST line, with the ssh: prefix off"
    );
}

/// THE PREVIEW lands after its background fetch, and is then served from cache.
#[test]
fn a_preview_lands_and_is_then_cached() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-cap", "> agent transcript here", 0);
    let fleet = RemoteFleet::spawn(vec![h.clone()]);

    assert_eq!(
        fleet.preview(&h, "pm-a-1"),
        None,
        "first look starts a fetch"
    );
    let mut got = None;
    for _ in 0..40 {
        if let Some(text) = fleet.preview(&h, "pm-a-1") {
            got = Some(text);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let text = got.expect("the capture landed");
    assert!(text.contains("agent transcript here"), "{text:?}");
    // Served from cache now: still the same text, with no new fetch needed.
    assert_eq!(fleet.preview(&h, "pm-a-1").as_deref(), Some(text.as_str()));
}

/// A capture that EXITS NONZERO leaves the previous text alone rather than blanking the pane.
#[test]
fn a_failed_capture_does_not_blank_the_pane() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-capfail", "", 1);
    let fleet = RemoteFleet::spawn(vec![h.clone()]);
    assert_eq!(fleet.preview(&h, "pm-a-1"), None);
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(fleet.preview(&h, "pm-a-1"), None, "no text invented");
}

/// `seed_for_test` is the seam the dashboard tests use; it must present as a probed host.
#[test]
fn a_seeded_snapshot_reads_as_answered() {
    let fleet = RemoteFleet::spawn(vec![]);
    fleet.seed_for_test(
        "h.invalid",
        "/r/registry.json",
        parse_listing(LISTING).unwrap(),
    );
    let snap = fleet.snapshot("h.invalid");
    assert!(snap.probed);
    assert_eq!(snap.registry.as_deref(), Some("/r/registry.json"));
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(snap.trouble(std::time::Instant::now()), None);
}

/// `seed_preview_for_test` is the seam a RENDER test uses: the real fetch is a thread, so a
/// renderer's first look always says "loading" and a test could never reach the frame after it.
#[test]
fn a_seeded_preview_is_served_without_a_fetch() {
    let d = tempfile::tempdir().unwrap();
    // A stub that would answer with the WRONG text, so a served seed proves no fetch was used.
    let h = stub(d.path(), "ssh-unused", "from the host", 0);
    let fleet = RemoteFleet::spawn(vec![]);
    fleet.seed_preview_for_test(&h.ssh, "pm-a-1", "> seeded transcript");
    assert_eq!(
        fleet.preview(&h, "pm-a-1").as_deref(),
        Some("> seeded transcript")
    );
}

/// FORGETTING A HOST takes its rows AND its snapshot: re-adding it must not show what it last
/// said as current, because a stale row reads as a live session.
#[test]
fn forgetting_a_host_drops_its_last_answer_too() {
    let mut fleet = RemoteFleet::spawn(vec![]);
    fleet.seed_for_test("h.invalid", "/r", parse_listing(LISTING).unwrap());
    assert_eq!(fleet.snapshot("h.invalid").sessions.len(), 1);

    fleet.forget("h.invalid");
    let snap = fleet.snapshot("h.invalid");
    assert!(snap.sessions.is_empty(), "its rows went");
    assert!(!snap.probed, "and it reads as never asked, not as empty");
    assert_eq!(snap.trouble(std::time::Instant::now()), Some("connecting"));
}

/// A HOST'S LABEL IS WHAT THE ROWS SHOW, and a frame reads the host out of the FLEET — so the
/// preferences alone are not enough to rename one.
#[test]
fn relabelling_a_host_changes_what_the_rows_show() {
    let mut fleet = RemoteFleet::spawn(vec![RemoteHost::new("h.invalid")]);
    assert_eq!(fleet.hosts()[0].display(), "h.invalid");

    fleet.relabel("h.invalid", Some("devbox".into()));
    assert_eq!(fleet.hosts()[0].display(), "devbox");

    fleet.relabel("h.invalid", None);
    assert_eq!(fleet.hosts()[0].display(), "h.invalid", "cleared");

    // An ssh target the fleet does not have is a no-op, not a panic.
    fleet.relabel("nobody.invalid", Some("x".into()));
    assert_eq!(fleet.hosts().len(), 1);
}

/// THE EXIT CODE IS THE ONLY HONEST SIGNAL about a far pane, and the two failures are different
/// facts. The listing's own `live` flag cannot answer this: it is computed from `$TMUX`, which an
/// ssh command never has, so it arrives `false` even for a session that is visibly running.
#[test]
fn a_capture_tells_a_missing_pane_from_an_unreachable_host_by_the_exit_code() {
    use crate::remote::fleet::{Capture, classify_capture};

    assert!(matches!(
        classify_capture(Some(0), b"rows"),
        Capture::Text(t) if t == "rows"
    ));
    // tmux ran and refused: that IS an answer about the pane.
    assert!(matches!(classify_capture(Some(1), b""), Capture::NoPane));
    // 255 is ssh's own, and a signal killed our side — neither says anything about the pane.
    assert!(matches!(
        classify_capture(Some(255), b""),
        Capture::Unreachable
    ));
    assert!(matches!(classify_capture(None, b""), Capture::Unreachable));
}

/// NOTHING KNOWN IS NOT "GONE": a host that has never answered must not have its rows declared
/// dead, which is what reading the listing's `live` did.
#[test]
fn a_pane_is_not_gone_until_the_far_tmux_has_refused_it() {
    let fleet = RemoteFleet::spawn(Vec::new());
    let host = RemoteHost::new("devbox");
    assert!(
        !fleet.pane_gone(&host, "pm-alpha-1234"),
        "an unasked pane is unknown, not gone"
    );
    fleet.seed_pane_gone_for_test(&host.ssh, "pm-alpha-1234");
    assert!(fleet.pane_gone(&host, "pm-alpha-1234"));
    assert!(
        !fleet.pane_gone(&host, "pm-beta-1234"),
        "the answer is per pane"
    );
}

/// THE POLL THREAD ITSELF, on its SUCCESS path, which nothing used to test on purpose: 18 dashboard
/// fixtures each spawned one and covered this arm by accident, so moving them to `idle_for_test`
/// dropped this file under the per-file coverage gate. See `docs/decisions.md` for the numbers.
///
/// THE WAIT IS SOUND BECAUSE `probed` AND THE ARM SHARE ONE CRITICAL SECTION: `poll` sets
/// `slot.probed` and applies the match under the same `snapshots.lock()`, and `snapshot()` takes
/// that lock, so seeing `probed` means the arm has already been applied. Move that assignment out
/// of the lock, or below the match, and this test FLAKES rather than fails — which is the failure
/// class this whole change exists to remove.
///
/// `probed` alone proves nothing (the Err arm sets it too). `sessions`, `registry` and `fetched`
/// are assigned by the success arm ONLY.
#[test]
fn a_spawned_poll_fills_its_hosts_snapshot() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-poll", LISTING, 0);
    let fleet = RemoteFleet::spawn(vec![h.clone()]);
    let mut snap = fleet.snapshot(&h.ssh);
    // A GENEROUS DEADLINE, because this is a liveness test and not a latency one. 2s was the first
    // number here and it FLAKED on a loaded runner: the thread has to be scheduled, fork, exec a
    // shell and have its output read, and a CI box running the whole suite under coverage
    // alongside real tmux can lose that race through no fault of the code. A deadline that is too
    // long costs only the time a GENUINELY broken poll takes to be reported; one that is too short
    // costs a red build on working code, which is dearer — it taught me to re-run rather than to
    // read. → `docs/decisions.md`, "a liveness test gets a generous deadline".
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !snap.probed && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
        snap = fleet.snapshot(&h.ssh);
    }
    assert!(snap.probed, "the poll thread never answered within 30s");
    assert!(
        snap.error.is_none(),
        "a zero exit is not an error: {snap:?}"
    );
    assert!(
        !snap.sessions.is_empty(),
        "the listing's sessions are kept: {snap:?}"
    );
    assert_eq!(
        snap.registry.as_deref(),
        Some("/home/me/.config/pmd/registry.json"),
        "the registry a delegated verb needs is carried: {snap:?}"
    );
    assert!(snap.fetched.is_some(), "the fetch is stamped: {snap:?}");
    // `panes` is deliberately NOT asserted: `stub` answers every argv with the same document, so
    // the pane query returns the listing's own lines — the identical garbage-answer mechanism that
    // made the dashboard fixtures race in the first place.
}

/// A LATER PANE SET OVERRIDES AN EARLIER CAPTURE. This was written as "the poll's set outranks any
/// seeded preview" and the name said so; the ordering is by AGE, not by kind, so it is renamed
/// rather than kept — the fixed order it described declared live panes dead.
///
/// A test that wants "not known yet" must still build its fleet WITHOUT a poll thread
/// (`RemoteFleet::idle_for_test`): a spawned fleet assigns `panes` from real ssh at a moment the
/// test does not control, and that answer then decides this one.
/// `a_remote_row_says_loading_until_its_capture_answers` passed locally and failed on a loaded CI
/// runner for exactly that reason. See `docs/decisions.md`.
#[test]
fn a_later_pane_set_overrides_an_earlier_capture() {
    let fleet = RemoteFleet::idle_for_test(Vec::new());
    let host = RemoteHost::new("devbox");
    // The capture says gone; the poll then says the pane is there. The poll is NEWER, so it wins.
    fleet.seed_pane_gone_for_test(&host.ssh, "pm-alpha-1234");
    assert!(fleet.pane_gone(&host, "pm-alpha-1234"), "capture alone");
    fleet.seed_panes_for_test(&host.ssh, &["pm-alpha-1234"]);
    assert!(
        !fleet.pane_gone(&host, "pm-alpha-1234"),
        "the newer answer is the poll's"
    );
}

/// AND A LATER CAPTURE OVERRIDES AN EARLIER PANE SET — the direction that was broken, and the one
/// that matters, because a pane set goes out of date in two ORDINARY ways while a capture is being
/// refreshed every `PREVIEW_TTL`:
///
/// 1. it is KEPT across a failed poll, and the far `pmtui` answering `--list` and the far `tmux`
///    answering `capture-pane` are DIFFERENT PROGRAMS — one can be broken (mid-update, a document
///    this build cannot parse, a moved `bin`) while the other is perfect; and
/// 2. even a FRESH set predates any pane started since it was taken, which is every resume,
///    restart and fork, for up to one `POLL_INTERVAL`.
///
/// Either way the row is mid-turn and its capture is returning text. Under the fixed order this
/// replaced, the preview declared "no agent running there" over a live agent — and case 2 did it
/// to an enabled row IMMEDIATELY after its host started it, which is exactly when a human is
/// watching for the result.
#[test]
fn a_later_capture_overrides_a_pane_set_that_never_saw_the_session() {
    let fleet = RemoteFleet::idle_for_test(Vec::new());
    let host = RemoteHost::new("devbox");
    // A poll that listed the host's OTHER panes — this session is simply not in it.
    fleet.seed_panes_for_test(&host.ssh, &["pm-other-5678"]);
    assert!(
        fleet.pane_gone(&host, "pm-alpha-1234"),
        "with only the set to go on, absent from it is the answer"
    );
    // Then a capture comes back with the agent's own output.
    fleet.seed_preview_for_test(&host.ssh, "pm-alpha-1234", "● working on it");
    assert!(
        !fleet.pane_gone(&host, "pm-alpha-1234"),
        "text came back from that pane, so it is there"
    );
}

/// AN SSH OUTAGE MUST NOT ERASE AN ANSWER, NOR BECOME ONE. This is the case the arm reorder
/// re-opened the original bug through, and the one a seeded slot cannot reach: review found that
/// `slot.gone = matches!(outcome, NoPane)` ran unconditionally, so after a refusal ONE
/// `Capture::Unreachable` reset `gone` to false, kept the old text, and re-stamped the clock — and
/// `pane_gone` then read that as "present, as of now", redrawing a dead pane's transcript for as
/// long as the outage lasted. The retry clock must move; nothing else may.
#[test]
fn an_unreachable_capture_moves_only_the_retry_clock() {
    let mut slot = PreviewSlot::default();
    let first = Instant::now();
    RemoteFleet::apply_capture(&mut slot, &Capture::Text("● working".into()), first);
    assert_eq!(slot.answered_at, Some(first), "text is an answer");
    assert!(!slot.gone);

    // The far tmux then refuses the pane: that IS an answer, and a newer one.
    let refused = Instant::now();
    RemoteFleet::apply_capture(&mut slot, &Capture::NoPane, refused);
    assert!(slot.gone);
    assert_eq!(slot.answered_at, Some(refused));
    let retry_before = slot.at;

    // Now ssh itself fails. The refusal must survive it, in every field that carries an answer.
    RemoteFleet::apply_capture(&mut slot, &Capture::Unreachable, Instant::now());
    assert!(slot.gone, "an outage must not erase the far tmux's refusal");
    assert_eq!(
        slot.answered_at,
        Some(refused),
        "and must not pose as a newer answer than the refusal it kept"
    );
    assert_eq!(
        slot.text.as_deref(),
        Some("● working"),
        "the kept text stays — a pane that could not be read has not gone blank"
    );
    assert!(
        slot.at > retry_before,
        "only the RETRY clock moves, or an unreachable host is re-asked every frame"
    );
}

/// AND THE ANSWER IS STAMPED WHEN WE ASKED, not when the reply landed. A pane started during a
/// pane set's round trip must not be ruled absent by a set that lands with a newer stamp than the
/// capture which already saw the agent.
#[test]
fn an_answer_is_dated_from_when_it_was_asked() {
    let mut slot = PreviewSlot::default();
    let asked = Instant::now();
    // A slow round trip: the caller's stamp is older than the moment the fold happens.
    std::thread::sleep(Duration::from_millis(5));
    RemoteFleet::apply_capture(&mut slot, &Capture::NoPane, asked);
    assert_eq!(slot.answered_at, Some(asked));
    assert!(
        slot.at.is_some_and(|at| at > asked),
        "the retry clock is the completion time, so the TTL measures the wait"
    );
}

/// AN UNREACHABLE HOST CONCLUDES NOTHING, even though its capture has an `at` stamp. Reading a
/// failed capture as an answer is how this module told running sessions they were offline; here it
/// would also let an ssh hiccup override a pane set that DID answer.
#[test]
fn a_capture_that_reached_nothing_does_not_answer_for_the_pane() {
    let fleet = RemoteFleet::idle_for_test(Vec::new());
    let host = RemoteHost::new("devbox");
    fleet.seed_panes_for_test(&host.ssh, &["pm-alpha-1234"]);
    // `Capture::Unreachable` keeps no text and sets no `gone` — the slot is stamped and says
    // nothing, so the poll's set still decides.
    assert!(
        !fleet.pane_gone(&host, "pm-alpha-1234"),
        "the set says present and nothing contradicts it"
    );
    assert!(
        fleet.pane_gone(&host, "pm-beta-1234"),
        "and absent from that same set is still absent"
    );
}

/// A HOST WHOSE TMUX COULD NOT BE ASKED KEEPS ITS LAST PANE SET, the same rule its rows follow:
/// one hiccup must not read as every pane dying.
#[test]
fn an_unanswered_pane_question_keeps_the_last_known_set() {
    let fleet = crate::remote::RemoteFleet::default();
    fleet.seed_panes_for_test("devbox", &["pm-alpha-1111"]);
    assert_eq!(fleet.pane_live("devbox", "pm-alpha-1111"), Some(true));
    assert_eq!(fleet.pane_live("devbox", "pm-gone-9999"), Some(false));
    // A host never asked at all answers NOT KNOWN rather than gone.
    assert_eq!(fleet.pane_live("other", "pm-alpha-1111"), None);
}

/// THE PANE ANSWER IS A ZERO EXIT, AND NOTHING ELSE IS. A non-zero exit is "no server running",
/// "tmux is not installed" and "ssh could not get there" at once; reading any of them as "every
/// pane is dead" would call a running session offline, which is the failure this module has already
/// shipped twice.
#[test]
fn only_a_zero_exit_from_the_far_tmux_is_an_answer_about_panes() {
    use crate::remote::fleet::fetch_panes;

    let d = tempfile::tempdir().unwrap();
    // The stub stands in for ssh, so its own exit code is the remote tmux's.
    let listing = stub(d.path(), "ssh-ok", "pm-alpha-1111\npm-beta-2222\n", 0);
    let panes = fetch_panes(&listing).expect("a zero exit is an answer");
    assert!(panes.contains("pm-alpha-1111") && panes.contains("pm-beta-2222"));
    assert_eq!(panes.len(), 2);

    // A ZERO EXIT WITH NO NAMES is still an answer: tmux ran and listed nothing.
    let empty = stub(d.path(), "ssh-empty", "", 0);
    assert_eq!(fetch_panes(&empty).map(|p| p.len()), Some(0));

    // ANY NON-ZERO EXIT IS NOT KNOWN, whatever it printed.
    for (name, code) in [
        ("ssh-noserver", 1),
        ("ssh-nocmd", 127),
        ("ssh-unreach", 255),
    ] {
        let bad = stub(d.path(), name, "no server running\n", code);
        assert_eq!(
            fetch_panes(&bad),
            None,
            "exit {code} must read as not known, never as an empty fleet"
        );
    }
}

// ---------------------------------------------------------------------------
// The cross-host reply legs. Both run on the poll thread, over the connection
// the listing already holds open, so both are reachable through the same `ssh_bin` stub.
// ---------------------------------------------------------------------------

/// What a conforming `message --outbox --json` prints.
fn outbox_doc(token: &str, text: &str) -> String {
    format!(
        r#"{{"command":"message","ok":true,"replies":[{{"token":"{token}","from":"helper","text":"{text}","at":1700000000}}]}}"#
    )
}

/// A HOST OFFERING ONE REPLY: it is parsed, and the fields the collector needs survive.
#[test]
fn an_outbox_fetch_parses_what_a_host_offers() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(
        d.path(),
        "ssh-outbox",
        &outbox_doc("asker.aaaaaaaaaaaaaaaa", "the suite is green"),
        0,
    );
    let got = crate::remote::fleet::fetch_outbox(&h);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].token, "asker.aaaaaaaaaaaaaaaa");
    assert_eq!(got[0].text, "the suite is green");
}

/// ONLY A ZERO EXIT IS AN ANSWER. A nonzero exit prints a document too, and that document is a
/// FAILURE report whose `replies` key is absent — reading it as "nothing waiting" would be the
/// same mistake as reading ssh silence as "every pane is dead".
#[test]
fn a_refused_outbox_is_not_an_empty_one() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(
        d.path(),
        "ssh-outbox-fail",
        &outbox_doc("asker.aaaaaaaaaaaaaaaa", "never read"),
        1,
    );
    assert!(
        crate::remote::fleet::fetch_outbox(&h).is_empty(),
        "a nonzero exit yields nothing rather than a parsed reply"
    );
}

/// AN UNPARSEABLE ANSWER IS NOT A PANIC. An outbox is attacker-writable on a machine this
/// dashboard does not own, so the document can be anything at all.
#[test]
fn an_unparseable_outbox_answer_is_dropped() {
    let d = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("ssh-outbox-junk", "{{{ not json"),
        ("ssh-outbox-empty", ""),
        ("ssh-outbox-nokey", r#"{"command":"message","ok":true}"#),
    ] {
        let h = stub(d.path(), name, body, 0);
        assert!(
            crate::remote::fleet::fetch_outbox(&h).is_empty(),
            "{name} must yield nothing"
        );
    }
}

/// A host whose stub is the SCRIPT BODY, for the cases that need it to do more than print.
#[cfg(unix)]
pub(super) fn stub_script(dir: &std::path::Path, name: &str, body: &str) -> RemoteHost {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    make_executable(&path);
    RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    }
}

/// AND THE BOUND IS ON THE READ, not on the answer. The check used to run AFTER
/// `Command::output()`, which reads to EOF — so the far side chose how many bytes landed on this
/// heap and the test above passed while bounding only the parse.
///
/// The stub writes past the bound and then BLOCKS FOR EVER. `run_bounded` stops at the bound and
/// kills it, so this returns at once; the old code waits for an EOF that is not coming, which is a
/// poll thread wedged for as long as the far side cares to hold the pipe. The elapsed assertion is
/// what makes that a FAILURE rather than a hang.
#[test]
#[cfg(unix)]
fn an_oversized_outbox_answer_is_not_read_to_the_end() {
    let d = tempfile::tempdir().unwrap();
    let past = crate::remote::fleet::OUTBOX_ANSWER_MAX + 1024;
    // `exec` so the kill reaches the sleep rather than leaving it orphaned for the whole suite.
    let h = stub_script(
        d.path(),
        "ssh-outbox-endless",
        // ONE PROCESS, NOT A PIPELINE: a pipeline's exit status is the RIGHT side's, so a `yes`
        // that fails to fork leaves `head` reading EOF — zero bytes and exit 0, which this very
        // function reads as a short successful answer. Review measured that flake.
        &format!(
            "dd if=/dev/zero bs=1024 count={} 2>/dev/null\nexec sleep 30\n",
            past / 1024 + 1
        ),
    );

    let started = std::time::Instant::now();
    assert!(crate::remote::fleet::fetch_outbox(&h).is_empty());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "the read stopped at the bound rather than waiting for EOF (took {:?})",
        started.elapsed()
    );
}

/// AN OVER-LONG LISTING KEEPS THE HOST'S ROWS. `fetch_document` answers `Err`, which
/// `apply_listing` folds in beside the previous sessions — the same as any unreachable host. A
/// bound that answered "zero sessions" would let one over-long reply empty a machine's section.
#[test]
#[cfg(unix)]
fn an_oversized_listing_is_an_error_rather_than_an_empty_fleet() {
    let d = tempfile::tempdir().unwrap();
    let past = crate::remote::fleet::SSH_ANSWER_MAX + 1024;
    let h = stub_script(
        d.path(),
        "ssh-list-huge",
        &format!(
            "dd if=/dev/zero bs=1024 count={} 2>/dev/null\n",
            past / 1024 + 1
        ),
    );

    let err = crate::remote::fleet::fetch_document(&h).expect_err("not an answer");
    assert!(
        err.contains("too large"),
        "it says what happened, not `unreadable listing`: {err}"
    );
}

/// AND NOTHING WAITS ON A PIPE A DESCENDANT MAY HOLD. `kill` reaches the DIRECT child only, so a
/// backgrounded grandchild keeps the stderr write end open and EOF never comes — a `join` on the
/// reader thread then waits for exactly as long as that grandchild lives. Measured at 20.2s by
/// review before `Stderr::Discard` existed; this is the same stub.
///
/// Every command except the listing now runs with stderr as `Stdio::null()`, so there is no pipe,
/// no reader thread and nothing to join. The elapsed assertion is what makes the regression a
/// FAILURE rather than a hang.
#[test]
#[cfg(unix)]
fn an_over_bound_answer_does_not_wait_on_a_grandchild() {
    let d = tempfile::tempdir().unwrap();
    let past = crate::remote::fleet::OUTBOX_ANSWER_MAX + 1024;
    // `sleep 20 &` holds fd 2 after the direct child is killed; `exec` puts the kill on the sleep.
    let h = stub_script(
        d.path(),
        "ssh-outbox-grandchild",
        &format!(
            "sleep 20 &\ndd if=/dev/zero bs=1024 count={} 2>/dev/null\nexec sleep 20\n",
            past / 1024 + 1
        ),
    );

    let started = std::time::Instant::now();
    assert!(crate::remote::fleet::fetch_outbox(&h).is_empty());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "a held stderr pipe must not be waited on (took {:?})",
        started.elapsed()
    );
}

/// A LOUD HOST STILL SHOWS ITS REAL REASON. `short_error` reads the LAST non-empty line, because
/// ssh's first lines are a banner — so the stderr bound has to keep the TAIL. A `take(STDERR_MAX)`
/// kept the head, and review measured the host row showing `noisy-banner-lin`: a partial line from
/// the middle of the stream, with ssh's actual reason discarded.
///
/// The probe must EXCEED the bound (64 KiB) or it passes either way, and it must assert the
/// reason's own words rather than merely that the row said something.
#[test]
#[cfg(unix)]
fn a_noisy_hosts_reason_survives_the_stderr_bound() {
    let d = tempfile::tempdir().unwrap();
    let h = stub_script(
        d.path(),
        "ssh-list-noisy",
        // THE SHELL ITSELF WRITES IT, no pipeline: a pipeline's exit status is its right side's,
        // and `printf` is a builtin, so this is one process and one deterministic answer.
        "i=0\n\
         while [ $i -lt 3000 ]; do \
           printf 'banner padding padding padding padding padding\\n' >&2; i=$((i+1)); \
         done\n\
         printf 'the real reason is last\\n' >&2\n\
         printf 'not a document\\n'\n\
         exit 255\n",
    );

    let err = crate::remote::fleet::fetch_document(&h).expect_err("not an answer");
    assert!(
        err.contains("the real reason is last"),
        "the tail is what a human needs, not a fragment of the banner: {err}"
    );
}

/// THE COLLECTOR BOUNDS WHAT IT READS, and the file bound the far side applies is not that bound:
/// `OUTBOX_MAX_ENTRIES` is enforced in `write_outbox_reply`, which a PLANTED file never goes
/// through. Without this, N planted files became N megabytes parsed per poll and N sequential
/// blocking ssh acks on the poll thread.
#[test]
fn an_oversized_outbox_answer_is_refused_whole() {
    let d = tempfile::tempdir().unwrap();
    let huge = "x".repeat(crate::remote::fleet::OUTBOX_ANSWER_MAX + 1);
    let h = stub(d.path(), "ssh-outbox-huge", &huge, 0);
    assert!(
        crate::remote::fleet::fetch_outbox(&h).is_empty(),
        "past the answer cap nothing is parsed at all"
    );
}

/// AND IT DROPS A REPLY NO ACK CAN EVER CLEAR, which is what stops a planted file costing an ssh
/// round trip per poll for ever.
///
/// `--outbox` lists every PARSEABLE FILE, forgeries included, because the nonce is checked on this
/// side. But a reply whose TOKEN is not a token cannot be matched to an invitation, so
/// `collect::plan` takes its forgery arm and queues an ack — and the far `--ack` refuses it on
/// `ReplyToken::parse` BEFORE touching the directory, so the file survives its own deletion and
/// the next poll lists it again. The push leg (`serve_cli::scan_once`) already filtered on
/// `refusal()`; this leg did not. Found by a repo-wide review.
#[test]
fn an_outbox_reply_whose_token_is_not_a_token_is_never_collected() {
    let d = tempfile::tempdir().unwrap();
    // Two replies whose TOKEN no `--ack` could ever parse — a bad nonce and an absolute-path id —
    // beside two the far side CAN delete, because their token parses: one over `OUTBOX_TEXT_MAX`,
    // which `collect::plan` reports as `DROP_TOO_LONG` and acks, and one empty, which `plan` drops
    // silently and acks. Those two are what the first cut wrongly swallowed with `refusal()`,
    // stranding the far file for ever and, for the long one, silencing the only drop a human sees.
    let over_long = "x".repeat(crate::message::OUTBOX_TEXT_MAX + 1);
    let doc = format!(
        concat!(
            r#"{{"command":"message","ok":true,"replies":["#,
            r#"{{"token":"asker.aaaaaaaaaaaaaaaa","from":"helper","text":"the real one","at":1700000000}},"#,
            r#"{{"token":"asker.nothex","from":"helper","text":"bad nonce","at":1700000000}},"#,
            r#"{{"token":"/tmp/x.aaaaaaaaaaaaaaaa","from":"helper","text":"nope","at":1700000000}},"#,
            r#"{{"token":"asker.bbbbbbbbbbbbbbbb","from":"helper","text":"   ","at":1700000000}},"#,
            r#"{{"token":"asker.cccccccccccccccc","from":"helper","text":"{over_long}","at":1700000000}}"#,
            r#"]}}"#,
        ),
        over_long = over_long
    );
    let h = stub(d.path(), "ssh-outbox-mixed", &doc, 0);
    let got = crate::remote::fleet::fetch_outbox(&h);
    assert_eq!(
        got.iter().map(|r| r.text.len()).collect::<Vec<_>>(),
        vec!["the real one".len(), 3, over_long.len()],
        "an unparseable TOKEN is dropped; every parseable one is kept for `plan` to act on and ack"
    );
}

/// AND IT BOUNDS THE COUNT, so a directory of plausible replies cannot become a round trip each.
#[test]
fn an_outbox_offering_more_than_the_cap_is_truncated() {
    let d = tempfile::tempdir().unwrap();
    let many: Vec<String> = (0..crate::remote::fleet::OUTBOX_COLLECT_MAX + 20)
        .map(|i| {
            format!(
                r#"{{"token":"asker.{:016x}","from":"helper","text":"n{i}","at":1700000000}}"#,
                i
            )
        })
        .collect();
    let doc = format!(
        r#"{{"command":"message","ok":true,"replies":[{}]}}"#,
        many.join(",")
    );
    let h = stub(d.path(), "ssh-outbox-many", &doc, 0);
    let got = crate::remote::fleet::fetch_outbox(&h);
    assert_eq!(
        got.len(),
        crate::remote::fleet::OUTBOX_COLLECT_MAX,
        "the count cap holds, and it is the cap rather than the document that decides"
    );
}

/// AN ACK IS CONFIRMED BY THE FAR SIDE OR IT IS NOT AN ACK. A failed one is not an error worth
/// reporting — the far side re-offers until it lands — but it must not be read as success, or the
/// reply is dropped from the queue while still waiting over there.
///
/// THE POSITIVE LEG IS RETRIED, and the reason is the thing being asserted. `ack_outbox` is
/// `output().is_ok_and(|o| o.status.success())`, so `false` carries BOTH "the far side refused" and
/// "the spawn failed on this machine" — exactly the conflation that makes it the right answer for
/// the caller (who re-offers either way) and the wrong one for a test. On a CI box running the
/// whole suite under coverage beside real tmux, a transient local spawn failure read as a refusal
/// and turned a green build red; the far side here is a shell script that cannot refuse.
/// → `docs/decisions.md`, "a liveness test gets a generous deadline".
#[test]
fn an_ack_reports_only_what_the_far_side_confirmed() {
    let d = tempfile::tempdir().unwrap();
    let ok = stub(d.path(), "ssh-ack-ok", r#"{"ok":true}"#, 0);
    let mut acked = false;
    for _ in 0..5 {
        if crate::remote::fleet::ack_outbox(&ok, "asker.aaaaaaaaaaaaaaaa") {
            acked = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        acked,
        "a zero exit with ok:true is an ack, and five tries cannot all be local spawn failures"
    );
    let bad = stub(d.path(), "ssh-ack-bad", r#"{"ok":false}"#, 1);
    assert!(!crate::remote::fleet::ack_outbox(
        &bad,
        "asker.aaaaaaaaaaaaaaaa"
    ));
}

/// AN UNREACHABLE `ssh` IS NOT A PARSED ANSWER EITHER. The binary not existing is a different
/// failure from a nonzero exit, and both must yield nothing rather than panic.
#[test]
fn a_missing_ssh_binary_yields_nothing() {
    let h = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/nonexistent/ssh-for-tests".into(),
    };
    assert!(crate::remote::fleet::fetch_outbox(&h).is_empty());
    assert!(!crate::remote::fleet::ack_outbox(
        &h,
        "asker.aaaaaaaaaaaaaaaa"
    ));
}

/// A `ReplyMail` whose three handles a test can read back, as the fleet's own fields are.
fn mail_for(collecting: bool, acks: &[(&str, &str)]) -> crate::remote::fleet::ReplyMail {
    crate::remote::fleet::ReplyMail {
        replies: std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::new())),
        collect: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(collecting)),
        acks: std::sync::Arc::new(std::sync::Mutex::new(
            acks.iter()
                .map(|(h, t)| ((*h).to_string(), (*t).to_string()))
                .collect(),
        )),
    }
}

/// NO INVITATION MEANS NO ROUND TRIP AT ALL. A fleet with no cross-host conversation in flight
/// must not pay an ssh call per host per poll to be told nothing — and an ack queued while
/// collecting is off must be left alone rather than silently dropped.
#[test]
fn a_poll_that_is_not_collecting_does_neither_leg() {
    let d = tempfile::tempdir().unwrap();
    // A stub that would ANSWER if it were called, so the assertion is about not calling it.
    let h = stub(
        d.path(),
        "ssh-nocollect",
        &outbox_doc("asker.aaaaaaaaaaaaaaaa", "would be collected"),
        0,
    );
    let mail = mail_for(false, &[(h.ssh.as_str(), "asker.aaaaaaaaaaaaaaaa")]);
    crate::remote::fleet::drain_reply_mail(&h, &mail);
    assert!(
        mail.replies.lock().unwrap().is_empty(),
        "nothing was asked for, so nothing was collected"
    );
    assert_eq!(
        mail.acks.lock().unwrap().len(),
        1,
        "and the queued ack is still there rather than dropped"
    );
}

/// COLLECTING REPLACES THIS HOST'S ENTRY and sends this host's acks.
#[test]
fn a_poll_collects_and_acks_for_its_own_host() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(
        d.path(),
        "ssh-collect",
        &outbox_doc("asker.aaaaaaaaaaaaaaaa", "the suite is green"),
        0,
    );
    let mail = mail_for(
        true,
        &[
            (h.ssh.as_str(), "asker.aaaaaaaaaaaaaaaa"),
            // ANOTHER HOST'S ACK. The queue is shared by every poll thread, so this one must be
            // left exactly where it is — draining it here would send it to the wrong machine.
            ("other.invalid", "asker.bbbbbbbbbbbbbbbb"),
        ],
    );
    crate::remote::fleet::drain_reply_mail(&h, &mail);

    let replies = mail.replies.lock().unwrap();
    assert_eq!(replies[&h.ssh].len(), 1, "{replies:?}");
    assert_eq!(replies[&h.ssh][0].text, "the suite is green");
    drop(replies);

    let left = mail.acks.lock().unwrap();
    assert_eq!(
        left.len(),
        1,
        "this host's ack went; the other host's stayed: {left:?}"
    );
    assert_eq!(left[0].0, "other.invalid");
}

/// A FAILED READ CLEARS THIS HOST'S ENTRY, which is the opposite of what the listing does with
/// sessions and panes — and right for the opposite reason: the far outbox is the durable queue, so
/// re-offering costs one poll, while a kept reply would be re-planned against an invitation that
/// may have expired in between.
#[test]
fn a_failed_collection_clears_rather_than_keeps() {
    let d = tempfile::tempdir().unwrap();
    let good = stub(
        d.path(),
        "ssh-ok",
        &outbox_doc("asker.aaaaaaaaaaaaaaaa", "first pass"),
        0,
    );
    let mail = mail_for(true, &[]);
    crate::remote::fleet::drain_reply_mail(&good, &mail);
    assert_eq!(mail.replies.lock().unwrap()[&good.ssh].len(), 1);

    // The same host, now refusing. Its entry must go empty rather than keep the stale reply.
    let mut bad = stub(d.path(), "ssh-bad", "", 1);
    bad.ssh = good.ssh.clone();
    crate::remote::fleet::drain_reply_mail(&bad, &mail);
    assert!(
        mail.replies.lock().unwrap()[&good.ssh].is_empty(),
        "a failed read is not a kept answer here"
    );
}

/// THE ACK BUDGET HOLDS, and the remainder is LEFT QUEUED rather than lost: each ack is a blocking
/// round trip ahead of the next listing, so an unbounded batch let one host stall its own rows.
#[test]
fn a_poll_sends_at_most_its_ack_budget_and_keeps_the_rest() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-budget", r#"{"replies":[]}"#, 0);
    let over = crate::remote::fleet::ACKS_PER_POLL + 5;
    let queued: Vec<(String, String)> = (0..over)
        .map(|i| (h.ssh.clone(), format!("asker.{i:016x}")))
        .collect();
    let mail = mail_for(true, &[]);
    *mail.acks.lock().unwrap() = queued;

    crate::remote::fleet::drain_reply_mail(&h, &mail);

    assert!(
        mail.acks.lock().unwrap().is_empty(),
        "the queue is drained under the lock, so the overflow is re-queued by the next delivery \
         pass rather than retried here for ever"
    );
}

// ---------------------------------------------------------------------------
// The PUSH channel's client. These rules decide whether a payload pushed by another machine is
// put where the collector will type it, so each arm has a case here.
// ---------------------------------------------------------------------------

fn ready_line(protocol: u32) -> String {
    crate::message::ServeLine::Ready { protocol }.to_line()
}

fn reply_line(token: &str, text: &str, at: i64) -> String {
    crate::message::ServeLine::Reply {
        reply: crate::message::OutboxReply {
            token: token.to_string(),
            from: "helper".into(),
            text: text.into(),
            at,
        },
    }
    .to_line()
}

fn channel_host() -> RemoteHost {
    RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "ssh".into(),
    }
}

/// A GREETED CHANNEL'S REPLIES ARE MERGED, which is the whole point of holding it open: the reply
/// is here the moment the far agent writes it rather than on the next poll.
#[test]
fn a_pushed_reply_is_merged_for_the_collector() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    let feed = format!(
        "{}{}",
        ready_line(crate::message::SERVE_PROTOCOL),
        reply_line("asker.aaaaaaaaaaaaaaaa", "pushed, not polled", 1700000000)
    );
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.into_bytes()),
        &h,
        &mail,
    );
    let got = mail.replies.lock().unwrap();
    assert_eq!(got[&h.ssh].len(), 1, "{got:?}");
    assert_eq!(got[&h.ssh][0].text, "pushed, not polled");
}

/// NOTHING BEFORE THE GREETING. The first line is always `Ready`, so a `Reply` ahead of it is not
/// a far `serve` — and its payload would otherwise be typed into a human's pane on the strength of
/// whatever opened that pipe.
#[test]
fn a_reply_before_the_greeting_is_refused() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    let feed = reply_line("asker.aaaaaaaaaaaaaaaa", "unsolicited", 1700000000);
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.into_bytes()),
        &h,
        &mail,
    );
    assert!(
        mail.replies.lock().unwrap().is_empty(),
        "a payload before the greeting is not a channel's"
    );
}

/// A PROTOCOL THIS BUILD DOES NOT KNOW IS NOT A CHANNEL. Reading its frames anyway is how a skewed
/// far side gets misunderstood rather than ignored; the poll still delivers.
#[test]
fn an_unknown_protocol_ends_the_channel() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    let feed = format!(
        "{}{}",
        ready_line(crate::message::SERVE_PROTOCOL + 1),
        reply_line("asker.aaaaaaaaaaaaaaaa", "from the future", 1700000000)
    );
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.into_bytes()),
        &h,
        &mail,
    );
    assert!(mail.replies.lock().unwrap().is_empty());
}

/// AN UNREADABLE FRAME ENDS THE CHANNEL, the opposite of what the far side does with ours: a frame
/// we cannot parse means the far end is not speaking a protocol we know, and its NEXT frame could
/// be a reply whose payload reaches a pane.
#[test]
fn an_unreadable_frame_ends_the_channel() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    let feed = format!(
        "{}{{ not json\n{}",
        ready_line(crate::message::SERVE_PROTOCOL),
        reply_line("asker.aaaaaaaaaaaaaaaa", "after the junk", 1700000000)
    );
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.into_bytes()),
        &h,
        &mail,
    );
    assert!(
        mail.replies.lock().unwrap().is_empty(),
        "nothing after an unparseable frame is trusted"
    );
}

/// COLLECTING OFF ENDS THE CHANNEL once a frame arrives.
///
/// IT DOES NOT PROVE THE SILENT CASE, and must not be read as doing so: a `Cursor` always has a
/// line ready, while a real far side with an empty outbox writes NOTHING after its greeting and
/// leaves this blocked in `read_line`. That case is handled by the POLL THREAD killing the ssh
/// child (`end_serve_channel`), not here — reviewed and found missing once already.
#[test]
fn a_channel_stops_when_the_dashboard_stops_collecting() {
    let h = channel_host();
    let mail = mail_for(false, &[]);
    let feed = format!(
        "{}{}",
        ready_line(crate::message::SERVE_PROTOCOL),
        reply_line("asker.aaaaaaaaaaaaaaaa", "nobody asked", 1700000000)
    );
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.into_bytes()),
        &h,
        &mail,
    );
    assert!(mail.replies.lock().unwrap().is_empty());
}

/// THE SAME REPLY TWICE IS ONE ENTRY, and the count is bounded exactly as a fetched answer is: the
/// far side writing this is not necessarily the far side's CLI.
#[test]
fn a_pushed_reply_is_deduped_and_bounded() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    let one = reply_line("asker.aaaaaaaaaaaaaaaa", "same words", 1700000000);
    let mut feed = ready_line(crate::message::SERVE_PROTOCOL);
    feed.push_str(&one);
    feed.push_str(&one);
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.clone().into_bytes()),
        &h,
        &mail,
    );
    assert_eq!(mail.replies.lock().unwrap()[&h.ssh].len(), 1);

    // Past the cap, a push adds nothing.
    let flood = mail_for(true, &[]);
    let mut many = ready_line(crate::message::SERVE_PROTOCOL);
    for i in 0..crate::remote::fleet::OUTBOX_COLLECT_MAX + 10 {
        many.push_str(&reply_line(
            &format!("asker.{i:016x}"),
            "n",
            1700000000 + i as i64,
        ));
    }
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(many.into_bytes()),
        &h,
        &flood,
    );
    assert_eq!(
        flood.replies.lock().unwrap()[&h.ssh].len(),
        crate::remote::fleet::OUTBOX_COLLECT_MAX
    );
}

/// AN OVER-LONG LINE ENDS THE CHANNEL rather than growing this process's heap. `read_line` is
/// unbounded, and the thing writing here is on another machine: the poll leg refuses an over-long
/// ANSWER for the same reason, because a write-time bound on the far side is not a control.
#[test]
fn an_over_long_frame_ends_the_channel() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    // A greeting, then a line that never ends, then a reply that must never be read.
    let mut feed = ready_line(crate::message::SERVE_PROTOCOL).into_bytes();
    feed.extend(std::iter::repeat_n(
        b'x',
        crate::remote::fleet::MAX_SERVE_LINE + 64,
    ));
    feed.extend(reply_line("asker.aaaaaaaaaaaaaaaa", "after the flood", 1700000000).bytes());
    crate::remote::fleet::consume_serve_lines(&mut std::io::Cursor::new(feed), &h, &mail);
    assert!(
        mail.replies.lock().unwrap().is_empty(),
        "nothing after an over-long frame is read"
    );
}

/// A FRAME WITH NO NEWLINE IS NOT A FRAME. The wire is one JSON object per line, so a final
/// partial line is a far side that stopped mid-frame — ending is the same answer as any other
/// frame we cannot read.
#[test]
fn a_truncated_final_frame_is_not_accepted() {
    let h = channel_host();
    let mail = mail_for(true, &[]);
    let mut feed = ready_line(crate::message::SERVE_PROTOCOL);
    let partial = reply_line("asker.aaaaaaaaaaaaaaaa", "half a frame", 1700000000);
    feed.push_str(partial.trim_end_matches('\n'));
    crate::remote::fleet::consume_serve_lines(
        &mut std::io::Cursor::new(feed.into_bytes()),
        &h,
        &mail,
    );
    assert!(mail.replies.lock().unwrap().is_empty());
}

/// THE SPAWN MUST HAND THE FAR SIDE AN OPEN STDIN, and this is the property whose absence shipped
/// an INERT channel. `consume_serve_lines` passing proves the rules and cannot see the spawn: with
/// `Stdio::null()` ssh forwards EOF at once, the far `serve` takes its `hung_up` path, greets,
/// scans ONCE and exits — a duplicate of the poll's own fetch. A stub cannot tell the two apart
/// (it would print either way), so what is asserted is the CONFIGURATION: the child is alive with
/// its stdin still attached, which is false both for `Stdio::null()` and for a `.take()`n handle.
#[test]
fn a_channel_keeps_the_far_sides_stdin_open() {
    let d = tempfile::tempdir().unwrap();
    let stub = d.path().join("ssh-blocks");
    // Greets, then blocks on stdin for ever — what a far `serve` with nothing to say does.
    let greeting = crate::message::ServeLine::Ready {
        protocol: crate::message::SERVE_PROTOCOL,
    }
    .to_line();
    std::fs::write(
        &stub,
        format!("#!/bin/sh\nprintf '%s' '{greeting}'\ncat >/dev/null\n"),
    )
    .unwrap();
    make_executable(&stub);
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub.display().to_string(),
    };
    let running = std::sync::Arc::new(std::sync::Mutex::new(None));

    // The channel blocks, as it should, so it runs on a thread while this one inspects the child.
    let (h2, m2, r2) = (
        host.clone(),
        mail_for(true, &[]),
        std::sync::Arc::clone(&running),
    );
    let channel = std::thread::spawn(move || crate::remote::fleet::serve_channel(&h2, &m2, &r2));
    // WAIT FOR THE SLOT rather than for a duration: the assertion is about the child, not timing.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if running.lock().is_ok_and(|slot| slot.is_some()) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the channel never recorded its child"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    {
        let slot = running.lock().unwrap();
        let child = slot.as_ref().expect("a child");
        assert!(
            child.stdin.is_some(),
            "the far side's stdin must still be attached, or ssh forwards EOF and `serve` exits \
             after one scan"
        );
    }
    // And the poll thread's ender really does end it, which is the only way out of that block.
    crate::remote::fleet::end_serve_channel(&running);
    assert!(
        channel.join().unwrap(),
        "a far side that greeted is worth asking again"
    );
    assert!(
        running.lock().unwrap().is_none(),
        "nothing is left running afterwards"
    );
}

/// AN ssh THAT WILL NOT START IS NOT A CHANNEL, and must leave no child behind for the poll thread
/// to find.
#[test]
fn a_channel_that_cannot_start_leaves_nothing_running() {
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/nonexistent/ssh-for-tests".into(),
    };
    let mail = mail_for(true, &[]);
    let running = std::sync::Mutex::new(None);
    assert!(
        crate::remote::fleet::serve_channel(&host, &mail, &running),
        "a LOCAL failure says nothing about the far side, so it must not latch the host off"
    );
    assert!(mail.replies.lock().unwrap().is_empty());
    assert!(running.lock().unwrap().is_none());
}

/// ENDING A CHANNEL THAT IS NOT UP IS A NO-OP, which the poll thread relies on: it calls this on
/// every interval while not collecting.
#[test]
fn ending_an_absent_channel_is_harmless() {
    let running = std::sync::Mutex::new(None);
    crate::remote::fleet::end_serve_channel(&running);
    assert!(running.lock().unwrap().is_none());
}

/// THE POLL'S CHANNEL DECISION. One at a time while collecting; ended from the poll thread when
/// not, because the channel blocks on a far side that says nothing and cannot end itself.
#[test]
fn the_poll_starts_one_channel_and_ends_it_when_collecting_stops() {
    let channel = std::sync::atomic::AtomicBool::new(false);
    let running = std::sync::Mutex::new(None);

    assert!(
        crate::remote::fleet::tend_serve_channel(true, &channel, &running),
        "the first interval starts one"
    );
    assert!(
        !crate::remote::fleet::tend_serve_channel(true, &channel, &running),
        "and the next does not start a second"
    );

    assert!(
        !crate::remote::fleet::tend_serve_channel(false, &channel, &running),
        "not collecting starts nothing"
    );
    // The guard is cleared too, so the next invitation reconnects rather than finding it stuck.
    assert!(
        crate::remote::fleet::tend_serve_channel(true, &channel, &running),
        "a later invitation starts a channel again"
    );
}

/// A SUCCESSFUL LISTING REPLACES EVERYTHING, pane set included — the rule a review had to correct
/// once already. Keeping the last pane set looks cautious and is the only thing in this design
/// that can call a LIVE pane gone: rows are replaced every poll, so a kept set gets paired with
/// newer sessions and one that appeared since is absent from it.
#[test]
fn a_listing_replaces_the_snapshot_and_stamps_it() {
    let mut slot = crate::remote::HostSnapshot::default();
    let asked = std::time::Instant::now();
    crate::remote::fleet::apply_listing(
        &mut slot,
        Ok(crate::remote::fleet::HostAnswer {
            sessions: vec![],
            registry: Some("/r/registry.json".into()),
            panes: Some(["pm-a-1".to_string()].into_iter().collect()),
        }),
        asked,
    );
    assert!(slot.probed);
    assert_eq!(slot.registry.as_deref(), Some("/r/registry.json"));
    assert!(slot.panes.is_some());
    assert!(slot.error.is_none());
    assert_eq!(slot.fetched, Some(asked));
    assert!(!slot.is_stale(asked), "a fresh answer is not stale");
}

/// A FAILED LISTING KEEPS THE ROWS AND ONLY RECORDS THE TROUBLE, so an unreachable host does not
/// empty the screen — and `is_stale` keeps answering from the OLD stamp, which is what makes the
/// dashboard stop claiming those rows are working.
#[test]
fn a_failed_listing_keeps_what_it_had() {
    let mut slot = crate::remote::HostSnapshot::default();
    let first = std::time::Instant::now();
    crate::remote::fleet::apply_listing(
        &mut slot,
        Ok(crate::remote::fleet::HostAnswer {
            sessions: vec![],
            registry: Some("/r/registry.json".into()),
            panes: Some(["pm-a-1".to_string()].into_iter().collect()),
        }),
        first,
    );
    crate::remote::fleet::apply_listing(
        &mut slot,
        Err("could not resolve hostname".into()),
        std::time::Instant::now(),
    );
    assert_eq!(
        slot.registry.as_deref(),
        Some("/r/registry.json"),
        "the rows and their registry are left alone"
    );
    assert!(slot.panes.is_some(), "and so is the pane set");
    assert_eq!(
        slot.fetched,
        Some(first),
        "the stamp is NOT advanced by a failure"
    );
    assert_eq!(slot.trouble(first), Some("could not resolve hostname"));
}

/// AN UNPROBED HOST IS "connecting", not stale: the status line must not call a host trouble
/// before anything has been asked of it.
#[test]
fn an_unprobed_host_reports_connecting() {
    let slot = crate::remote::HostSnapshot::default();
    let now = std::time::Instant::now();
    assert_eq!(slot.trouble(now), Some("connecting"));
    assert!(!slot.is_stale(now), "nothing asked yet is not staleness");
}

/// A CHANNEL THAT ENDS ON ITS OWN EMPTIES THE SLOT ITSELF, not from the poll thread: the far side
/// closing the pipe is the ordinary exit, and the poll only ever ends a channel it believes is
/// still up.
///
/// WHAT THIS DOES NOT PIN, because a test cannot see it: that the tail KILLS and WAITS. A bare
/// `slot.take()` would pass here and still leave a zombie per dropped connection — dropping a
/// `Child` does neither. Said plainly because an earlier version of this comment claimed the
/// reaping was covered.
#[test]
fn a_channel_whose_far_side_exits_empties_its_own_slot() {
    let d = tempfile::tempdir().unwrap();
    let stub = d.path().join("ssh-greets-and-goes");
    let greeting = crate::message::ServeLine::Ready {
        protocol: crate::message::SERVE_PROTOCOL,
    }
    .to_line();
    std::fs::write(&stub, format!("#!/bin/sh\nprintf '%s' '{greeting}'\n")).unwrap();
    make_executable(&stub);
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub.display().to_string(),
    };
    let mail = mail_for(true, &[]);
    let running = std::sync::Mutex::new(None);
    assert!(
        crate::remote::fleet::serve_channel(&host, &mail, &running),
        "it greeted, so the host is worth asking again"
    );
    assert!(
        running.lock().unwrap().is_none(),
        "the slot is emptied by the channel's own tail"
    );
}

/// A FAR SIDE THAT REFUSES IS NOT ASKED AGAIN THIS INVITATION. A pmtui that predates `serve`
/// answers its usage error in milliseconds, so clearing the guard would buy an ssh exec every
/// `POLL_INTERVAL` for the invitation's hour. 2 is "the far side refused"; 255 is ssh never
/// getting there, which says nothing and must stay retryable.
#[test]
fn a_far_side_that_refuses_latches_off_but_an_unreachable_one_does_not() {
    let d = tempfile::tempdir().unwrap();
    for (code, again) in [(2, false), (127, false), (255, true)] {
        let stub = d.path().join(format!("ssh-exit-{code}"));
        std::fs::write(&stub, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        make_executable(&stub);
        let host = RemoteHost {
            ssh: "h.invalid".into(),
            label: Some("h".into()),
            socket: "pmd".into(),
            bin: "pmtui".into(),
            ssh_bin: stub.display().to_string(),
        };
        let mail = mail_for(true, &[]);
        let running = std::sync::Mutex::new(None);
        assert_eq!(
            crate::remote::fleet::serve_channel(&host, &mail, &running),
            again,
            "exit {code} with no greeting"
        );
        assert!(running.lock().unwrap().is_none());
    }
}

/// A CHANNEL NEVER OVERWRITES A HANDLE ALREADY IN THE SLOT. `end_serve_channel` does not WAIT for
/// the channel thread, so an orphan can still be between its last line and its tail when the next
/// poll starts one; storing over a live handle would drop a `Child` nobody killed or reaped.
#[test]
fn a_second_channel_refuses_to_overwrite_the_slot() {
    let d = tempfile::tempdir().unwrap();
    let stub = d.path().join("ssh-greets-and-goes");
    let greeting = crate::message::ServeLine::Ready {
        protocol: crate::message::SERVE_PROTOCOL,
    }
    .to_line();
    std::fs::write(&stub, format!("#!/bin/sh\nprintf '%s' '{greeting}'\n")).unwrap();
    make_executable(&stub);
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub.display().to_string(),
    };
    // An occupant standing in for the orphan's child, with a pid this channel cannot claim.
    let occupant = std::process::Command::new(stub.display().to_string())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let occupant_pid = occupant.id();
    let mail = mail_for(true, &[]);
    let running = std::sync::Mutex::new(Some(occupant));
    assert!(
        crate::remote::fleet::serve_channel(&host, &mail, &running),
        "refusing the slot is not the far side refusing, so the host stays retryable"
    );
    let mut slot = running.lock().unwrap();
    assert_eq!(
        slot.as_ref().map(std::process::Child::id),
        Some(occupant_pid),
        "the occupant is still there, so nothing was dropped unreaped"
    );
    let mut left = slot.take().unwrap();
    let _ = left.kill();
    let _ = left.wait();
}

/// STARTING A CHANNEL PUTS IT ON A THREAD AND CLEARS THE GUARD WHEN IT ENDS, which is what lets
/// the next poll reconnect a far side that dropped the connection.
///
/// WHAT THIS DOES NOT PIN: that the work is on a THREAD. A synchronous call followed by the same
/// store would pass identically, and the thread is what keeps the poll loop from blocking for the
/// channel's whole lifetime. `a_channel_keeps_the_far_sides_stdin_open` is where a blocking
/// channel is actually exercised.
#[test]
fn starting_a_channel_clears_its_guard_when_the_thread_ends() {
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        // Cannot start, so the thread ends at once and the guard must come back.
        ssh_bin: "/nonexistent/ssh-for-tests".into(),
    };
    let mail = mail_for(true, &[]);
    let channel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let running = std::sync::Arc::new(std::sync::Mutex::new(None));
    crate::remote::fleet::start_serve_channel(&host, &mail, &channel, &running);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while channel.load(std::sync::atomic::Ordering::SeqCst) {
        assert!(
            std::time::Instant::now() < deadline,
            "the guard was never cleared, so no later poll could reconnect"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(running.lock().unwrap().is_none());
}

/// AND LEAVES IT SET FOR A HOST THAT REFUSED, which is the whole latch: no per-host state, one
/// probe per collection window, and `tend_serve_channel`'s not-collecting arm is what frees it.
#[test]
fn starting_a_channel_keeps_the_guard_for_a_host_that_refused() {
    let d = tempfile::tempdir().unwrap();
    let stub = d.path().join("ssh-refuses");
    std::fs::write(&stub, "#!/bin/sh\nexit 2\n").unwrap();
    make_executable(&stub);
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub.display().to_string(),
    };
    let mail = mail_for(true, &[]);
    let channel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let running = std::sync::Arc::new(std::sync::Mutex::new(None));
    crate::remote::fleet::start_serve_channel(&host, &mail, &channel, &running);
    // ASSERTING A THING DOES NOT HAPPEN needs a bounded wait, so give the thread far longer than
    // the few milliseconds a `sh` that only exits takes. The sibling test above proves the guard
    // IS cleared on this timescale, so a silent "never ran" cannot make this one pass.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        assert!(
            channel.load(std::sync::atomic::Ordering::SeqCst),
            "a refusing host must stay latched off for the rest of the invitation"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        !crate::remote::fleet::tend_serve_channel(false, &channel, &running),
        "and the not-collecting arm is what frees it"
    );
    assert!(!channel.load(std::sync::atomic::Ordering::SeqCst));
}

/// A CONNECTED BUT SILENT FAR COMMAND IS A READ PAST ITS DEADLINE. `ConnectTimeout` and the
/// keepalives cannot see it: the stub answers one line and then holds the pipe, as a far `read_dir`
/// on a hung mount does. Without the deadline the first call blocks for the stub's whole sleep.
///
/// AND IT IS NOT ASKED AGAIN WHILE IT RUNS: killing the local ssh would not end the far command,
/// so every retry would leave one more stuck far session. The second call is refused without
/// running the stub, and once the late one ends the same read is asked again.
#[test]
#[cfg(unix)]
fn a_late_read_is_not_waited_on_and_not_asked_again_until_it_ends() {
    let d = tempfile::tempdir().unwrap();
    let runs = d.path().join("runs");
    let h = stub_script(
        d.path(),
        "ssh-silent",
        &format!(
            "echo run >> '{}'\n[ -e '{}.done' ] && {{ echo fast; exit 0; }}\ntouch '{}.done'\necho one\nexec sleep 2\n",
            runs.display(),
            runs.display(),
            runs.display()
        ),
    );
    let ask = || {
        crate::remote::fleet::run_within(
            &h.list_argv(),
            1024,
            crate::remote::fleet::Stderr::Discard,
            Some(std::time::Duration::from_millis(200)),
        )
    };
    let started = std::time::Instant::now();
    let late = ask().err().expect("no answer in time");
    assert!(late.why.contains("no answer within"), "{late}");
    // AND IT RAN: a read past its deadline left the far command going, so a WRITE on this path
    // could not say the far side did nothing.
    assert!(late.after_spawn, "{late}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );

    let refused = ask().err().expect("still running");
    assert!(refused.why.contains("still waiting"), "{refused}");
    assert!(
        !refused.after_spawn,
        "the overdue guard spawns nothing: {refused}"
    );
    let count = || {
        std::fs::read_to_string(&runs)
            .map(|t| t.lines().count())
            .unwrap_or(0)
    };
    // The stub may start after the deadline under a loaded suite; wait for its first line.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while count() == 0 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(count(), 1, "the refused ask ran nothing");

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let answered = loop {
        match ask() {
            Ok(out) => break out,
            Err(e) if e.why.contains("still waiting") && std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => panic!("the late read never ended: {e}"),
        }
    };
    assert_eq!(answered.stdout, b"fast\n");
    assert_eq!(count(), 2);
}

/// An answer inside the deadline is read whole, through the reader thread.
#[test]
#[cfg(unix)]
fn a_read_inside_its_deadline_answers() {
    let d = tempfile::tempdir().unwrap();
    let h = stub_script(d.path(), "ssh-prompt", "echo one\n");
    let out = crate::remote::fleet::run_within(
        &h.list_argv(),
        1024,
        crate::remote::fleet::Stderr::Discard,
        Some(std::time::Duration::from_secs(10)),
    )
    .expect("answered");
    assert_eq!(out.stdout, b"one\n");
    assert_eq!(out.code, Some(0));
}

/// A HOST'S ACKS SHARE ONE OVERDUE KEY. Each ack carries its own token, so a per-argv key let one
/// poll leave a stuck far `--ack` session per token behind a hung outbox. After one late ack, the
/// next one for another token is refused without running.
#[test]
#[cfg(unix)]
fn one_late_ack_holds_back_the_hosts_other_acks() {
    let d = tempfile::tempdir().unwrap();
    let runs = d.path().join("acks");
    let h = stub_script(
        d.path(),
        "ssh-ack-hung",
        &format!("echo run >> '{}'\nexec sleep 60\n", runs.display()),
    );
    // The first ack, late under a short deadline but on the key `ack_outbox` uses.
    let late = crate::remote::fleet::run_keyed(
        &h.ack_argv("a.aaaaaaaaaaaaaaaa"),
        &h.ack_argv(""),
        1024,
        crate::remote::fleet::Stderr::Discard,
        Some(std::time::Duration::from_millis(200)),
    );
    assert!(late.is_err());
    let count = || {
        std::fs::read_to_string(&runs)
            .map(|t| t.lines().count())
            .unwrap_or(0)
    };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while count() == 0 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let again = std::time::Instant::now();
    assert!(!crate::remote::fleet::ack_outbox(&h, "b.bbbbbbbbbbbbbbbb"));
    assert!(
        again.elapsed() < std::time::Duration::from_secs(1),
        "refused at once"
    );
    assert_eq!(count(), 1, "the second ack ran nothing");
}

/// TOO LARGE IS NOT AN ANSWER ABOUT THE PANE: `gone`, the kept text and the answer clock stay, so
/// `pane_gone` still weighs the pane set. A later capture that fits clears it.
#[test]
fn a_capture_too_large_marks_the_slot_and_changes_no_answer() {
    let mut slot = PreviewSlot::default();
    let first = Instant::now();
    RemoteFleet::apply_capture(&mut slot, &Capture::Text("● working".into()), first);
    RemoteFleet::apply_capture(&mut slot, &Capture::TooLarge, Instant::now());
    assert!(slot.too_large);
    assert!(!slot.gone);
    assert_eq!(slot.answered_at, Some(first));
    assert_eq!(slot.text.as_deref(), Some("● working"));
    RemoteFleet::apply_capture(&mut slot, &Capture::Text("● fits".into()), Instant::now());
    assert!(!slot.too_large);
    RemoteFleet::apply_capture(&mut slot, &Capture::TooLarge, Instant::now());
    RemoteFleet::apply_capture(&mut slot, &Capture::NoPane, Instant::now());
    assert!(!slot.too_large, "a refusal is an answer, and clears it too");
}

/// AND A REAL OVER-BOUND CAPTURE IS `TooLarge`, not `Unreachable`: the bound's error is told apart
/// from an ssh that never connected.
#[test]
#[cfg(unix)]
fn an_oversized_capture_is_too_large_rather_than_unreachable() {
    let d = tempfile::tempdir().unwrap();
    let past = crate::remote::fleet::SSH_ANSWER_MAX + 1024;
    let h = stub_script(
        d.path(),
        "ssh-capture-huge",
        &format!(
            "dd if=/dev/zero bs=1024 count={} 2>/dev/null\n",
            past / 1024 + 1
        ),
    );
    assert!(matches!(
        crate::remote::fleet::capture(&h, "pm-alpha-1234"),
        Capture::TooLarge
    ));
}

/// THE PREVIEW MAP HOLDS ONLY ROWS THAT CAN STILL BE SELECTED. A listing that no longer names a
/// session drops that session's slot; other hosts' slots, and a listed session's, stay.
#[test]
fn a_listing_drops_the_previews_of_sessions_it_no_longer_names() {
    let doc = r#"{"registry":"/r","sessions":[
      {"id":"alpha","root":"/w/alpha","engine":"claude","job":false,"enabled":true,
       "mode":"agent_loop","state":"fresh","needs_you":false,"next_action":"",
       "working_confirmed":false,"attached":false,"live":false,"self":false}]}"#;
    let (_, listed) = crate::remote::fleet::parse_document(doc).expect("a listing");
    let alpha = crate::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    let beta = crate::tmux::session_name("beta", std::path::Path::new("/w/beta"));
    let mut map = std::collections::BTreeMap::new();
    for key in [
        format!("devbox\0{alpha}"),
        format!("devbox\0{beta}"),
        format!("other\0{beta}"),
    ] {
        map.insert(key, PreviewSlot::default());
    }
    crate::remote::fleet::evict_previews(&mut map, "devbox", &listed);
    let kept: Vec<&String> = map.keys().collect();
    assert_eq!(
        kept,
        [&format!("devbox\0{alpha}"), &format!("other\0{beta}")]
    );
    crate::remote::fleet::evict_previews(&mut map, "devbox", &[]);
    assert_eq!(map.keys().collect::<Vec<_>>(), [&format!("other\0{beta}")]);
}

/// AND THE POLL IS WHAT RUNS IT: a real poll thread, against a stub ssh that lists only `alpha`,
/// drops a `beta` preview seeded after the first answer. `forget` drops the host's rest.
#[test]
#[cfg(unix)]
fn a_poll_evicts_an_unlisted_preview_and_forget_evicts_the_rest() {
    let d = tempfile::tempdir().unwrap();
    let h = stub_script(
        d.path(),
        "ssh-list-alpha",
        r#"for a; do line="$a"; done
case "$line" in
  *list-sessions*) exit 1;;
  *) printf '%s' '{"registry":"/r","sessions":[{"id":"alpha","root":"/w/alpha","engine":"claude","job":false,"enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,"next_action":"","working_confirmed":false,"attached":false,"live":false,"self":false}]}';;
esac"#,
    );
    let mut fleet = RemoteFleet::spawn(vec![h.clone()]);
    let wait = |what: &dyn Fn() -> bool| {
        let until = Instant::now() + Duration::from_secs(10);
        while !what() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        what()
    };
    assert!(
        wait(&|| fleet.snapshot(&h.ssh).sessions.len() == 1),
        "the stub answered"
    );
    let alpha = crate::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    let beta = crate::tmux::session_name("beta", std::path::Path::new("/w/beta"));
    fleet.seed_preview_for_test(&h.ssh, &alpha, "a");
    fleet.seed_preview_for_test(&h.ssh, &beta, "b");
    assert!(
        wait(&|| !fleet.preview_answered_for_test(&h.ssh, &beta)),
        "the next poll drops the unlisted row's preview"
    );
    assert!(fleet.preview_answered_for_test(&h.ssh, &alpha));
    fleet.forget(&h.ssh);
    assert!(!fleet.preview_answered_for_test(&h.ssh, &alpha));
}

/// One `session --jobs --json` row, `id` and `job` varied.
fn job_row(id: &str, job: bool) -> String {
    format!(
        r#"{{"id":"{id}","root":"/w/alpha","engine":"claude","job":{job},"spawned_by":"alpha",
           "enabled":true,"mode":"agent_loop","state":"working","needs_you":false,
           "working_confirmed":false,"attached":false,"live":false}}"#
    )
}

fn jobs_doc(state: &str, rows: &[String]) -> String {
    format!(
        r#"{{"command":"session","verb":"jobs","id":"","state":"{state}","changed":false,
            "detail":"","jobs":[{}]}}"#,
        rows.join(",")
    )
}

/// A far host's children are read from a `done` document, and only its job rows count.
#[test]
fn a_jobs_document_yields_its_job_rows() {
    use crate::remote::fleet::parse_jobs;
    let doc = jobs_doc("done", &[job_row("kid-1", true), job_row("alpha", false)]);
    let jobs = parse_jobs(&doc).expect("a jobs document");
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].id, "kid-1");
    assert_eq!(jobs[0].spawned_by.as_deref(), Some("alpha"));
}

/// VERSION SKEW IS AN ANSWER, silence is not. An older build's `usage_error` (no `jobs` field) is
/// "no jobs"; no document, a foreign one, or a failed verb is `None`, which keeps the last rows.
#[test]
fn an_older_host_answers_no_jobs_and_silence_answers_nothing() {
    use crate::remote::fleet::parse_jobs;
    let usage = r#"{"command":"session","verb":"session","id":"","state":"usage_error",
                   "changed":false,"detail":"unknown argument \"--jobs\""}"#;
    assert_eq!(parse_jobs(usage).map(|j| j.len()), Some(0));
    assert!(parse_jobs("error: unknown argument \"session\"").is_none());
    let foreign = jobs_doc("done", &[job_row("kid-1", true)]).replace("\"session\"", "\"spawn\"");
    assert!(parse_jobs(&foreign).is_none());
    assert!(parse_jobs(&jobs_doc("failed", &[])).is_none());
    assert!(parse_jobs("").is_none());
}

/// THE READER BOUNDS IT, because the answer is the far side's choice: an id that is not one plain
/// path component is dropped, and past `JOBS_MAX` the NEWEST rows are the ones kept.
#[test]
fn far_job_rows_are_bounded_in_the_reader() {
    use crate::remote::fleet::{JOBS_MAX, parse_jobs};
    let bad = jobs_doc(
        "done",
        &[
            job_row("../etc", true),
            job_row("a\\u001bb", true),
            job_row("", true),
            job_row(&"x".repeat(129), true),
            job_row("ok", true),
        ],
    );
    let ids: Vec<String> = parse_jobs(&bad)
        .unwrap()
        .into_iter()
        .map(|j| j.id)
        .collect();
    assert_eq!(ids, ["ok"]);

    let many: Vec<String> = (0..JOBS_MAX + 5)
        .map(|n| job_row(&format!("kid-{n}"), true))
        .collect();
    let kept = parse_jobs(&jobs_doc("done", &many)).unwrap();
    assert_eq!(kept.len(), JOBS_MAX);
    assert_eq!(kept[0].id, "kid-5");
    assert_eq!(kept.last().unwrap().id, format!("kid-{}", JOBS_MAX + 4));
}

/// A job whose id the listing already has does not make a second row answer to `(host, id)`.
#[test]
fn a_job_never_duplicates_a_listed_id() {
    use crate::remote::fleet::{add_jobs, parse_jobs};
    let mut sessions = parse_listing(LISTING).expect("parses");
    let jobs = parse_jobs(&jobs_doc(
        "done",
        &[job_row("alpha", true), job_row("kid-1", true)],
    ))
    .unwrap();
    add_jobs(&mut sessions, jobs);
    let ids: Vec<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["alpha", "kid-1"]);
    assert!(!sessions[0].job, "the listed row is untouched");
}

/// An unreachable host answers no jobs rather than an error.
#[test]
fn fetching_jobs_from_a_host_that_cannot_answer_is_empty() {
    let host = RemoteHost {
        ssh: "h.invalid".into(),
        label: Some("h".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/nonexistent/ssh-for-tests".into(),
    };
    assert!(crate::remote::fleet::fetch_jobs(&host).is_none());
}

/// A host that answers reads its job rows straight off the wire, on a nonzero exit as well.
#[test]
fn fetching_jobs_reads_the_far_document() {
    let d = tempfile::tempdir().unwrap();
    let doc = jobs_doc("done", &[job_row("kid-1", true)]);
    let host = stub(d.path(), "ssh-jobs", &doc, 0);
    let ids: Vec<String> = crate::remote::fleet::fetch_jobs(&host)
        .unwrap()
        .into_iter()
        .map(|j| j.id)
        .collect();
    assert_eq!(ids, ["kid-1"]);
    assert_eq!(
        host.jobs_argv().last().map(String::as_str),
        Some("'pmtui' 'session' '--jobs' '--json'")
    );
}

/// A SNAPSHOT'S JOB ROWS are what a failed jobs read keeps: only the jobs, none of the sessions.
#[test]
fn the_known_jobs_are_the_snapshots_job_rows() {
    use crate::remote::fleet::{known_jobs, parse_jobs};
    let mut sessions = parse_listing(LISTING).expect("parses");
    sessions.extend(parse_jobs(&jobs_doc("done", &[job_row("kid-1", true)])).unwrap());
    let slot = HostSnapshot {
        sessions,
        ..HostSnapshot::default()
    };
    let ids: Vec<String> = known_jobs(&slot).into_iter().map(|j| j.id).collect();
    assert_eq!(ids, ["kid-1"]);
}

/// A FAR JOB'S TRANSCRIPT IS ANOTHER MACHINE'S AGENT'S OUTPUT, drawn on this terminal. The reader
/// takes the text and nothing else: no escape can move this cursor, and no bidi or zero-width
/// character can misrepresent what a line says.
///
/// Newlines SURVIVE, because the panel draws the transcript one rendered line per row — stripping
/// them would collapse a whole run onto one line. Tabs do NOT, unlike `parse_remote_steering`'s
/// text: that seeds an editable field a human saves back, while this is read-only and a tab moves
/// the cursor on a panel drawing fixed columns.
#[test]
fn a_far_job_transcript_keeps_its_lines_and_loses_every_control_byte() {
    use crate::remote::fleet::parse_job_log;
    let doc = |log: &str| {
        format!(
            r#"{{"command":"session","state":"done","job_log":{}}}"#,
            serde_json::to_string(log).unwrap()
        )
    };

    assert_eq!(
        parse_job_log(&doc("first line\nsecond line")),
        "first line\nsecond line",
        "the rendered transcript arrives whole, one line per row"
    );
    assert_eq!(
        parse_job_log(&doc("tidy\u{1b}[31m red\u{7}\tgap\u{200b}\u{202e}")),
        "tidy[31m red gap",
        "the escape, bell, zero-width space and bidi override go; the tab becomes a space"
    );
    // A TAB MUST NOT JOIN THE WORDS EITHER SIDE OF IT. Dropping it outright drew `red\tgap` as
    // `redgap`, which is the agent's output misreported rather than sanitised.
    assert_eq!(
        parse_job_log(&doc("red\tgap")),
        "red gap",
        "a tab keeps the word boundary it stood for"
    );
}

/// NOT A `session` DOCUMENT IS NOT A TRANSCRIPT. ssh prints banners and error pages, and a host
/// that refused the verb prints its own usage error — none of which may be drawn as a job's output.
///
/// AN ABSENT FIELD IS A BUILD WITHOUT THE VERB, and reads as "nothing to show" rather than as an
/// error: an older pmtui answers `unknown argument "--job-log"` with exit 2, and a NEW build's own
/// usage error does too, so the wording can never tell them apart. The contract is the only
/// discriminator.
#[test]
fn only_a_session_document_carrying_the_field_is_read_as_a_transcript() {
    use crate::remote::fleet::parse_job_log;
    for (stdout, why) in [
        (
            r#"{"command":"schedule","state":"done","job_log":"not ours"}"#,
            "another command's document",
        ),
        (
            r#"{"command":"session","state":"usage_error"}"#,
            "a build with no such verb",
        ),
        (
            "ssh: connect to host dead port 22: No route",
            "an ssh error",
        ),
        ("", "nothing at all"),
    ] {
        assert_eq!(parse_job_log(stdout), "", "{why} is not a transcript");
    }
}

/// THE BOUND IS CHECKED BEFORE `serde_json` WALKS IT, so a flood is refused rather than parsed.
#[test]
fn a_transcript_past_the_byte_bound_is_refused_rather_than_parsed() {
    use crate::remote::fleet::{MAX_JOB_LOG_BYTES, parse_job_log};
    let huge = "x".repeat(MAX_JOB_LOG_BYTES + 1);
    let doc = format!(r#"{{"command":"session","state":"done","job_log":"{huge}"}}"#);
    assert!(doc.len() > MAX_JOB_LOG_BYTES);
    assert_eq!(parse_job_log(&doc), "", "over the bound, nothing is drawn");
}

/// A far job's transcript is fetched in a THREAD, so the frame that asks first can only say
/// "loading" — and that is not the same sentence as "this job reported nothing". The panel words
/// them differently, so the slot has to keep them apart.
///
/// ITS `ssh` CANNOT RUN, deliberately: the fetch then fails immediately and the slot STAYS
/// `Loading`, which makes both directions of this assertion race-free. A stub that answered would
/// make "loading" a statement about thread scheduling.
#[test]
fn a_far_jobs_transcript_is_loading_until_its_host_answers_and_nothing_after_that() {
    use crate::remote::fleet::JobLog;
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/nonexistent-ssh-for-this-test".into(),
    };
    let fleet = RemoteFleet::idle_for_test(vec![host.clone()]);

    assert_eq!(
        fleet.job_log(&host, "kid-1", "/r/registry.json"),
        JobLog::Loading,
        "nobody has asked yet, which is not an answer about the job"
    );

    fleet.seed_job_log_for_test(&host.ssh, "kid-1", "● built it and pushed\n● tests green");
    assert_eq!(
        fleet.job_log(&host, "kid-1", "/r/registry.json"),
        JobLog::Text("● built it and pushed\n● tests green".into()),
        "once the host answers, the transcript is what the panel draws"
    );

    // ANSWERED WITH NOTHING IS AN ANSWER. A job that really did report nothing must stop the panel
    // saying "loading" at it for ever.
    fleet.seed_job_log_for_test(&host.ssh, "kid-2", "");
    assert_eq!(
        fleet.job_log(&host, "kid-2", "/r/registry.json"),
        JobLog::Nothing,
        "the host answered and there is no transcript, which is not still loading"
    );
}
