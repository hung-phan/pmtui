//! What the dashboard is allowed to believe about a host it cannot currently see.

use std::time::{Duration, Instant};

use crate::remote::fleet::{HostSnapshot, STALE_AFTER, parse_document, parse_listing, short_error};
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
fn stub(dir: &std::path::Path, name: &str, stdout: &str, code: i32) -> RemoteHost {
    let path = dir.join(name);
    std::fs::write(
        &path,
        format!("#!/bin/sh\ncat <<'STUBEOF'\n{stdout}\nSTUBEOF\nexit {code}\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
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
    for _ in 0..200 {
        if snap.probed {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        snap = fleet.snapshot(&h.ssh);
    }
    assert!(snap.probed, "the poll thread never answered within 2s");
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

/// THE POLL'S PANE SET OUTRANKS A SEEDED PREVIEW, which is why a test that wants "not known yet"
/// must build its fleet WITHOUT a poll thread (`RemoteFleet::idle_for_test`). A spawned fleet
/// assigns `panes` from real ssh at a moment the test does not control, and this precedence then
/// decides the answer: `a_remote_row_says_loading_until_its_capture_answers` passed locally and
/// failed on a loaded CI runner for exactly that reason. See `docs/decisions.md`.
#[test]
fn a_polled_pane_set_answers_before_any_seeded_preview() {
    let fleet = RemoteFleet::idle_for_test(Vec::new());
    let host = RemoteHost::new("devbox");
    // The preview says gone; the poll then says the pane is there. The poll wins.
    fleet.seed_pane_gone_for_test(&host.ssh, "pm-alpha-1234");
    assert!(fleet.pane_gone(&host, "pm-alpha-1234"), "preview alone");
    fleet.seed_panes_for_test(&host.ssh, &["pm-alpha-1234"]);
    assert!(
        !fleet.pane_gone(&host, "pm-alpha-1234"),
        "the poll's own set is the answer once it exists"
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
