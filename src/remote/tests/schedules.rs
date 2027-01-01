//! Reading another host's scheduled tasks, where the one rule is that a failure must never read
//! as "that host has no tasks". → `docs/decisions.md`, "a scheduled task's host is its registry,
//! not a field on the task".

use crate::remote::fleet::{
    RemoteSchedules, SCHEDULES_ANSWER_MAX, SCHEDULES_MAX, fetch_schedules, parse_schedules,
};
use crate::remote::tests::fleet::{stub, stub_script};

/// The document `pmtui schedule --list --json` prints, as this build prints it.
const LISTED: &str = r#"{
  "command": "schedule",
  "verb": "list",
  "id": "",
  "state": "done",
  "changed": false,
  "pmd_ready": true,
  "detail": "1 scheduled task",
  "registry": "/home/me/.config/pmd/registry.json",
  "entries": [
    {"id":"sched-1","folder":"/w/alpha","at_sod":32400,"task":"tidy the backlog","enabled":false}
  ]
}"#;

/// What an older pmtui answers the `schedule` WORD with: its generic usage document, exit 2, and
/// no `command` field it could possibly carry.
const OLD_BINARY: &str = r#"{
  "schema_version": 1,
  "request_id": null,
  "state": "usage_error",
  "receipt": null,
  "error": {"code": "invalid_argument", "message": "unknown argument \"schedule\""},
  "detail": null
}"#;

/// One entry, as the far side prints it.
fn entry(id: &str, cron: &str) -> String {
    format!(r#"{{"id":"{id}","folder":"/w","cron":"{cron}","task":"t","enabled":true}}"#)
}

fn listed(entries: &[String]) -> String {
    format!(
        r#"{{"command":"schedule","verb":"list","id":"","state":"done","changed":false,
            "pmd_ready":false,"detail":"","registry":"/r/registry.json","entries":[{}]}}"#,
        entries.join(",")
    )
}

/// THE WHOLE ANSWER: the tasks, and the registry the far host resolved. The caller keys an entry
/// by `(ssh target, registry, id)`, so the path is part of the answer and not something it works
/// out for itself.
#[test]
fn a_real_schedule_document_yields_its_entries_and_registry() {
    let RemoteSchedules::Listed {
        registry, entries, ..
    } = parse_schedules(Some(0), LISTED)
    else {
        panic!("the shipped document shape is an answer");
    };
    assert_eq!(registry, "/home/me/.config/pmd/registry.json");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, "sched-1");
    assert_eq!(
        entries[0].cron, "0 9 * * *",
        "a far host on an older build sends at_sod, and it reads as the rule it always was"
    );
    assert_eq!(entries[0].folder, std::path::Path::new("/w/alpha"));
    assert!(
        !entries[0].enabled,
        "the far side's own value, not a default"
    );
}

/// ZERO TASKS IS AN ANSWER, and it still names the registry — a caller has to be able to offer a
/// host that has nothing scheduled yet.
#[test]
fn a_host_with_no_tasks_still_names_its_registry() {
    assert_eq!(
        parse_schedules(Some(0), &listed(&[])),
        RemoteSchedules::Listed {
            registry: "/r/registry.json".to_string(),
            entries: Vec::new(),
            tz_offset_secs: None,
            last_runs: Default::default(),
        }
    );
}

/// EXIT 2 IS TWO DIFFERENT ANSWERS, and the `command` field is what separates them: an old binary
/// cannot print it, so its refusal is `Unsupported` — never an empty list, which would silently
/// retire every task that host holds. A build that KNOWS the verb says what was wrong with the
/// arguments instead.
#[test]
fn exit_two_tells_an_old_binary_from_a_bad_argument() {
    assert_eq!(
        parse_schedules(Some(2), OLD_BINARY),
        RemoteSchedules::Unsupported
    );
    // Not installed at all: no document, a shell's own code.
    assert_eq!(
        parse_schedules(Some(127), "pmtui: command not found"),
        RemoteSchedules::Unsupported
    );
    let bad_argument = r#"{"command":"schedule","verb":"usage","id":"","state":"usage_error",
        "changed":false,"pmd_ready":false,"detail":"unknown argument \"--wat\""}"#;
    assert_eq!(
        parse_schedules(Some(2), bad_argument),
        RemoteSchedules::Refused("unknown argument \"--wat\"".to_string())
    );
}

/// A FAR REFUSAL IS NOT SILENCE EITHER: a schedules file that host cannot read is its own answer,
/// in its own words, and still not an empty list.
#[test]
fn a_far_failure_is_refused_in_its_own_words() {
    let failed = r#"{"command":"schedule","verb":"list","id":"","state":"failed","changed":false,
        "pmd_ready":false,"detail":"could not read /r/.schedules.json: expected value"}"#;
    assert_eq!(
        parse_schedules(Some(1), failed),
        RemoteSchedules::Refused("could not read /r/.schedules.json: expected value".to_string())
    );
    // AND THE WORDS ARE THE FAR SIDE'S, so they are cut to one line of a row like any other
    // reason this module shows: the read bound alone would admit megabytes of prose.
    let shouting = format!(
        r#"{{"command":"schedule","state":"failed","detail":"{}"}}"#,
        "x".repeat(500)
    );
    let RemoteSchedules::Refused(why) = parse_schedules(Some(1), &shouting) else {
        panic!("refused");
    };
    assert_eq!(why.chars().count(), 60, "{why}");
    // A `done` document with no `entries` is not a listing: `--list` always carries them.
    let no_entries = r#"{"command":"schedule","verb":"enable","id":"sched-1","state":"done",
        "changed":true,"pmd_ready":true,"detail":"sched-1: on","registry":"/r"}"#;
    assert!(matches!(
        parse_schedules(Some(0), no_entries),
        RemoteSchedules::Refused(_)
    ));
}

/// A TRANSPORT FAILURE IS NOT A VERDICT. 255 is ssh's own code and a signal killed our side, so
/// neither says anything about the far host — the same reading `classify_capture` gives them.
#[test]
fn a_transport_failure_is_reported_as_one() {
    assert_eq!(
        parse_schedules(Some(255), "ssh: connect to host h port 22: timed out"),
        RemoteSchedules::Unreachable("unreachable".to_string())
    );
    assert_eq!(
        parse_schedules(None, ""),
        RemoteSchedules::Unreachable("unreachable".to_string())
    );
    // A ZERO EXIT WITH JUNK establishes nothing either, and must not read as "no tasks".
    assert_eq!(
        parse_schedules(Some(0), "not a document"),
        RemoteSchedules::Unreachable("unreadable answer".to_string())
    );
    assert!(matches!(
        parse_schedules(Some(0), ""),
        RemoteSchedules::Unreachable(_)
    ));
    // A DOCUMENT FROM SOME OTHER SURFACE is not this one, however well it parses.
    assert_eq!(
        parse_schedules(
            Some(0),
            r#"{"command":"session","state":"done","entries":[]}"#
        ),
        RemoteSchedules::Unreachable("unreadable answer".to_string())
    );
}

/// THE READER BOUNDS AND VALIDATES WHAT THE FAR HOST SENT, because the answer is that machine's
/// choice: an id that is not one plain path component is dropped, an absurdly long rule is dropped,
/// a repeated id makes ONE row, and past `SCHEDULES_MAX` the rest is left.
///
/// A RULE THIS BUILD CANNOT PARSE IS KEPT, deliberately, because it can still be drawn honestly as
/// its own text with no next occurrence beside it. Only the length is bounded here.
#[test]
fn far_entries_are_bounded_in_the_reader() {
    let doc = listed(&[
        entry("../etc", "0 0 * * *"),
        entry("a\\u001bb", "0 0 * * *"),
        entry("", "0 0 * * *"),
        entry(&"x".repeat(129), "0 0 * * *"),
        entry("long", &"0,".repeat(80)),
        entry("ok", "1 0 * * *"),
        entry("ok", "2 0 * * *"),
    ]);
    let RemoteSchedules::Listed { entries, .. } = parse_schedules(Some(0), &doc) else {
        panic!("still an answer");
    };
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["ok"], "one row per id, and nothing unusable");
    assert_eq!(
        entries[0].cron, "1 0 * * *",
        "the FIRST claim on the id wins"
    );

    let many: Vec<String> = (0..SCHEDULES_MAX + 5)
        .map(|n| entry(&format!("sched-{n}"), "0 0 * * *"))
        .collect();
    let RemoteSchedules::Listed { entries, .. } = parse_schedules(Some(0), &listed(&many)) else {
        panic!("still an answer");
    };
    assert_eq!(entries.len(), SCHEDULES_MAX);
}

/// A HOST THAT ANSWERS, over the same stubbed `ssh` seam every other fetch is tested through.
#[test]
#[cfg(unix)]
fn a_fetch_reads_a_real_document() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-sched", LISTED, 0);
    let RemoteSchedules::Listed {
        registry, entries, ..
    } = fetch_schedules(&h)
    else {
        panic!("answered");
    };
    assert_eq!(registry, "/home/me/.config/pmd/registry.json");
    assert_eq!(entries.len(), 1);
}

/// AN OVER-LONG ANSWER IS REFUSED WHOLE, and the bound is on the READ: the stub writes past it and
/// then blocks for ever, so a reader that waited for EOF would hang here rather than fail. What
/// comes back is UNKNOWN, never a short list — a truncated document is not that host's schedule.
#[test]
#[cfg(unix)]
fn an_oversized_answer_is_unknown_rather_than_a_short_list() {
    let d = tempfile::tempdir().unwrap();
    let h = stub_script(
        d.path(),
        "ssh-sched-huge",
        // One process, never a pipeline: a pipeline's status is the right side's. `exec` puts the
        // kill on the sleep rather than orphaning it for the rest of the suite.
        &format!(
            "dd if=/dev/zero bs=1024 count={} 2>/dev/null\nexec sleep 30\n",
            SCHEDULES_ANSWER_MAX / 1024 + 1
        ),
    );
    let started = std::time::Instant::now();
    let answer = fetch_schedules(&h);
    assert!(
        matches!(&answer, RemoteSchedules::Unreachable(e) if e.contains("too large")),
        "{answer:?}"
    );
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "the read stopped at the bound rather than waiting for EOF (took {:?})",
        started.elapsed()
    );
}

/// AND A HOST THAT CANNOT BE REACHED AT ALL reports the transport, not an empty schedule.
#[test]
#[cfg(unix)]
fn an_unreachable_host_is_not_an_empty_schedule() {
    let d = tempfile::tempdir().unwrap();
    let h = stub(d.path(), "ssh-sched-down", "ssh: connect failed", 255);
    assert_eq!(
        fetch_schedules(&h),
        RemoteSchedules::Unreachable("unreachable".to_string())
    );
}

/// A FAR SUMMARY IS AGENT-AUTHORED TEXT FROM ANOTHER MACHINE, drawn in a column on this terminal.
/// It is clamped and stripped of every control byte, bidi and zero-width character, exactly as a far
/// job's transcript is.
///
/// AND A RUN WITH NO ENTRY IS DROPPED. `bound_entries` caps the list at `SCHEDULES_MAX`; without
/// the same bound on this map a far host could send any number of keys about tasks it did not list,
/// and the map would outgrow the list it is supposed to be about.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
#[test]
fn a_far_last_run_is_bounded_to_the_list_it_is_about_and_sanitised() {
    let doc = format!(
        r#"{{"command":"schedule","verb":"list","id":"","state":"done","changed":false,
            "pmd_ready":false,"detail":"","registry":"/r/registry.json",
            "entries":[{{"id":"sched-1","folder":"/w","cron":"0 9 * * *","task":"t","enabled":true}}],
            "last_runs":{{
              "sched-1":{{"state":"failed","summary":{},"occurrence":1700000000}},
              "sched-ghost":{{"state":"done","summary":"about a task not in the list","occurrence":1}}
            }}}}"#,
        serde_json::to_string("tidy\u{1b}[31m red\u{7}\u{200b}\u{202e} end").unwrap()
    );

    let RemoteSchedules::Listed { last_runs, .. } = parse_schedules(Some(0), &doc) else {
        panic!("a well-formed document lists");
    };

    assert_eq!(
        last_runs.keys().collect::<Vec<_>>(),
        ["sched-1"],
        "a run about a task this answer did not carry is dropped"
    );
    assert_eq!(
        last_runs["sched-1"].summary.as_deref(),
        Some("tidy[31m red end"),
        "the escape, bell, zero-width space and bidi override are all gone"
    );
    assert_eq!(
        last_runs["sched-1"].state,
        crate::spawn::ReceiptState::Failed
    );
}

/// A HOST THAT PREDATES THE FIELD SENDS NO MAP, which is not an error and not a claim about any
/// task: it reads exactly as a task that has never fired, and the column draws them alike.
#[test]
fn a_far_list_without_last_runs_is_an_empty_map_rather_than_a_refusal() {
    let RemoteSchedules::Listed { last_runs, .. } = parse_schedules(Some(0), &listed(&[])) else {
        panic!("a list with no `last_runs` is still a list");
    };
    assert!(last_runs.is_empty());
}
