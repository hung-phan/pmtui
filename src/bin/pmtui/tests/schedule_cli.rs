//! `pmtui schedule` — the verbs, the exit-code families, and the traps a far caller depends on.
//!
//! The traps are the point of this surface, and each one here is a defect a design review named:
//! a retried create minting two tasks, a toggle that is not safe to retry, a write that overwrites
//! a change the caller never saw, a time or a folder interpreted on the wrong machine, a saved
//! task reported as a running one, and a write that proceeds with no lock.
//! → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task".

use std::path::{Path, PathBuf};

use agent_manager::scheduler::{ScheduleEntry, schedules_path};

use super::{Args, Output, ScheduleDeps, Verb, exit_code, parse, render, usage};
// From the DASHBOARD's test tree, because this file is a submodule of `schedule_cli` rather than
// of `tests`: its `super` is the command, not the test tree.
use crate::tests::acquire_free_lease;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

fn parsed(words: &[&str]) -> Args {
    parse(&argv(words))
        .expect("parses")
        .expect("not the help form")
}

fn rejected(words: &[&str]) -> Output {
    parse(&argv(words)).expect_err("is a usage error")
}

/// A registry path and a folder that exists, which is all this surface reads: it never loads the
/// registry itself, only `<registry>.schedules.json` beside it.
fn fixture() -> (tempfile::TempDir, PathBuf, String) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let registry = dir.path().join("registry.json");
    (dir, registry, folder.display().to_string())
}

fn no_pmd(_reg: &Path, _socket: &str) -> crate::daemonctl::DaemonEnsure {
    crate::daemonctl::DaemonEnsure::Failed("no pmd in this test".into())
}

/// One verb against a real temp registry. `--registry` is always given, so neither the
/// environment nor the default is consulted.
fn run_verb(reg: &Path, words: &[&str]) -> Output {
    run_verb_with(reg, words, &no_pmd)
}

fn run_verb_with(
    reg: &Path,
    words: &[&str],
    start_pmd: &dyn Fn(&Path, &str) -> crate::daemonctl::DaemonEnsure,
) -> Output {
    let mut words = argv(words);
    words.push("--registry".into());
    words.push(reg.display().to_string());
    let args = parse(&words).expect("parses").expect("not help");
    let deps = ScheduleDeps {
        env: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
        start_pmd: &|reg, socket| start_pmd(reg, socket),
    };
    super::run(&args, &deps)
}

fn on_disk(reg: &Path) -> Vec<ScheduleEntry> {
    crate::app::schedule::load_schedules(reg).unwrap().entries
}

fn expectation(entry: &ScheduleEntry) -> String {
    serde_json::to_string(entry).unwrap()
}

/// `--create` with the four arguments it needs, as a far dashboard sends them.
fn create(reg: &Path, folder: &str, at: &str, task: &str, op: &str) -> Output {
    run_verb(
        reg,
        &[
            "--create", "--folder", folder, "--at", at, "--task", task, "--op-id", op,
        ],
    )
}

// ---- parsing ---------------------------------------------------------------------------

#[test]
fn every_verb_parses() {
    assert_eq!(parsed(&["--list"]).verb, Verb::List);
    assert_eq!(
        parsed(&[
            "--create", "--folder", "/tmp", "--at", "09:00", "--task", "sweep", "--op-id", "op-1",
        ])
        .verb,
        Verb::Create {
            tz_offset_secs: None,
            folder: "/tmp".into(),
            cron: "0 9 * * *".into(),
            task: "sweep".into(),
            agent: None,
            model: None,
            op_id: "op-1".into(),
        }
    );
    assert_eq!(
        parsed(&["--enable", "sched-1"]).verb,
        Verb::SetEnabled {
            id: "sched-1".into(),
            on: true
        }
    );
    assert_eq!(
        parsed(&["--disable", "sched-1"]).verb,
        Verb::SetEnabled {
            id: "sched-1".into(),
            on: false
        }
    );
    let seen = ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-1".into(),
        folder: "/tmp".into(),
        cron: "0 9 * * *".into(),
        task: "sweep".into(),
        agent: None,
        model: None,
        enabled: true,
    };
    assert_eq!(
        parsed(&["--delete", "sched-1", "--expect", &expectation(&seen)]).verb,
        Verb::Delete {
            id: "sched-1".into(),
            expect: Box::new(seen.clone()),
        }
    );
    assert_eq!(
        parsed(&[
            "--edit",
            "sched-1",
            "--expect",
            &expectation(&seen),
            "--at",
            "10:30",
        ])
        .verb,
        Verb::Edit {
            tz_offset_secs: None,
            id: "sched-1".into(),
            expect: Box::new(seen),
            folder: None,
            cron: Some("30 10 * * *".into()),
            task: None,
            agent: None,
            model: None,
        }
    );
}

/// TWO VERBS IS A USAGE ERROR, not last-one-wins: "enable and also delete" has no safe reading.
#[test]
fn two_verbs_are_refused() {
    let out = rejected(&["--enable", "a", "--disable", "a"]);
    assert_eq!(out.state, "usage_error");
    assert_eq!(exit_code(&out), 2);
}

#[test]
fn the_arguments_each_verb_needs_are_required() {
    // A create needs all four, and the op id by name: without it a retry mints a second task.
    assert_eq!(
        exit_code(&rejected(&[
            "--create", "--folder", "/tmp", "--at", "09:00", "--task", "x"
        ])),
        2
    );
    assert!(
        rejected(&["--create", "--at", "09:00", "--task", "x", "--op-id", "o"])
            .detail
            .contains("--folder"),
    );
    assert!(
        rejected(&[
            "--create", "--folder", "/tmp", "--task", "x", "--op-id", "o"
        ])
        .detail
        .contains("--at"),
    );
    assert!(
        rejected(&[
            "--create", "--folder", "/tmp", "--at", "09:00", "--op-id", "o"
        ])
        .detail
        .contains("--task"),
    );
    // A write that overwrites or removes somebody's task may not run without what was SEEN.
    assert!(
        rejected(&["--edit", "sched-1", "--at", "09:00"])
            .detail
            .contains("--expect"),
    );
    assert!(
        rejected(&["--delete", "sched-1"])
            .detail
            .contains("--expect")
    );
    // An edit has to name something to change.
    assert!(
        rejected(&[
            "--edit",
            "sched-1",
            "--expect",
            r#"{"id":"sched-1","folder":"/tmp","at_sod":0,"task":"x","enabled":true}"#,
        ])
        .detail
        .contains("at least one"),
    );
    // And no verb at all is a usage error, not a default.
    assert_eq!(exit_code(&rejected(&["--json"])), 2);
}

/// THE EXPECTATION IS BOUND TO THE ENTRY IT NAMES. An expectation read for one task cannot
/// authorise a write to another, however the caller came to hold it.
#[test]
fn an_expectation_for_another_entry_is_refused() {
    let other = ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-2".into(),
        folder: "/tmp".into(),
        cron: "0 0 * * *".into(),
        task: "x".into(),
        agent: None,
        model: None,
        enabled: true,
    };
    let out = rejected(&["--delete", "sched-1", "--expect", &expectation(&other)]);
    assert_eq!(exit_code(&out), 2);
    assert!(out.detail.contains("sched-2"), "{}", out.detail);
}

/// A MODIFIER BELONGS TO ITS VERB. Accepting one the verb never reads lets a caller believe it
/// asked for something this invocation did not do.
#[test]
fn a_modifier_the_verb_does_not_read_is_refused() {
    for words in [
        vec!["--list", "--folder", "/tmp"],
        vec!["--enable", "a", "--at", "09:00"],
        vec!["--disable", "a", "--task", "x"],
        vec!["--delete", "a", "--op-id", "o"],
        vec![
            "--create",
            "--folder",
            "/tmp",
            "--at",
            "09:00",
            "--task",
            "x",
            "--op-id",
            "o",
            "--expect",
            r#"{"id":"a","folder":"/tmp","at_sod":0,"task":"x","enabled":true}"#,
        ],
    ] {
        let out = rejected(&words);
        assert_eq!(exit_code(&out), 2, "{words:?} → {}", out.detail);
    }
    // `--start-pmd` is a modifier too, and a read verb starts nothing.
    assert_eq!(exit_code(&rejected(&["--list", "--start-pmd"])), 2);
}

#[test]
fn malformed_values_are_usage_errors() {
    assert_eq!(exit_code(&rejected(&["--at", "9am", "--list"])), 2);
    assert_eq!(exit_code(&rejected(&["--edit"])), 2);
    // A value that is one of this surface's own flags is a MISSING value.
    assert_eq!(exit_code(&rejected(&["--edit", "--json"])), 2);
    // An op id becomes an entry id, so it is bounded and plain.
    for bad in ["", "op id", "../escape", &"o".repeat(65)] {
        let out = rejected(&[
            "--create", "--folder", "/tmp", "--at", "09:00", "--task", "x", "--op-id", bad,
        ]);
        assert_eq!(exit_code(&out), 2, "{bad:?}");
    }
    // Over the cap is refused HERE, not at the launch: pmd would have spent the day first and the
    // broker's `invalid_request` reaches nobody who can fix it.
    let huge = "a".repeat(agent_manager::scheduler::MAX_TASK_BYTES + 1);
    let out = rejected(&[
        "--create", "--folder", "/tmp", "--at", "09:00", "--task", &huge, "--op-id", "o",
    ]);
    assert_eq!(exit_code(&out), 2);
    assert!(out.detail.contains("over the 4096 cap"), "{}", out.detail);
    // An empty task is a shell that expanded to nothing, not a task.
    assert_eq!(
        exit_code(&rejected(&[
            "--create", "--folder", "/tmp", "--at", "09:00", "--task", "  ", "--op-id", "o"
        ])),
        2
    );
    assert_eq!(exit_code(&rejected(&["--delete", "a", "--expect", "{"])), 2);
    assert_eq!(exit_code(&rejected(&["--list", "--wat"])), 2);
}

#[test]
fn help_is_not_an_error() {
    assert!(parse(&argv(&["--help"])).expect("help parses").is_none());
    assert!(parse(&argv(&["-h"])).expect("help parses").is_none());
    assert!(super::help().contains("pmtui schedule"));
}

/// THE EXIT-CODE CONTRACT. A caller branches on these, so each family is pinned.
#[test]
fn the_exit_code_families_are_fixed() {
    for (state, code) in [("done", 0), ("busy", 3), ("failed", 1), ("usage_error", 2)] {
        let out = Output {
            tz_offset_secs: None,
            command: "schedule",
            verb: "create",
            id: "sched-1".into(),
            state,
            changed: false,
            pmd_ready: false,
            detail: String::new(),
            registry: None,
            entries: None,
            last_runs: None,
        };
        assert_eq!(exit_code(&out), code, "{state}");
    }
}

/// THE VERSION-SKEW DISCRIMINATOR, on every document including a usage error: a new build's usage
/// error exits 2 exactly as an old build's "unknown argument" does.
#[test]
fn every_document_names_the_command() {
    let err = rejected(&["--list", "--wat"]);
    assert_eq!(err.command, "schedule");
    assert_eq!(usage("x".into()).command, "schedule");
    let doc: serde_json::Value =
        serde_json::from_str(&render(&err, true)).expect("a usage error is still JSON");
    assert_eq!(doc["command"], "schedule");
    // Plain prints the one line a human reads.
    assert_eq!(render(&err, false), err.detail);
}

// ---- the traps -------------------------------------------------------------------------

/// TRAP 1: A LOST SSH REPLY FOLLOWED BY A RETRY MUST NOT MINT TWO SCHEDULES. The operation id is
/// recorded as the entry id, so the second call finds the first attempt and creates nothing.
#[test]
fn a_create_is_idempotent_on_its_operation_id() {
    let (_d, reg, folder) = fixture();
    let first = create(&reg, &folder, "09:00", "sweep the logs", "op-1");
    assert_eq!((first.state, first.changed), ("done", true));
    assert_eq!(first.id, "sched-op-1");
    assert_eq!(on_disk(&reg).len(), 1);

    let again = create(&reg, &folder, "09:00", "sweep the logs", "op-1");
    assert_eq!(
        (again.state, again.changed),
        ("done", false),
        "a retry is not an error and changes nothing"
    );
    assert_eq!(exit_code(&again), 0);
    assert_eq!(
        on_disk(&reg).len(),
        1,
        "the retry minted NO second schedule"
    );

    // A different operation id is a different task.
    create(&reg, &folder, "10:00", "sweep the logs", "op-2");
    assert_eq!(on_disk(&reg).len(), 2);
}

/// An id already spoken for by a DIFFERENT task is refused: answering "already in that state" for
/// it would tell the caller its own task is saved when another one is.
#[test]
fn a_reused_operation_id_naming_another_task_is_refused() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep the logs", "op-1");
    let out = create(&reg, &folder, "09:00", "something else", "op-1");
    assert_eq!(exit_code(&out), 1);
    assert_eq!(on_disk(&reg)[0].task, "sweep the logs");
}

/// TRAP 2: ENABLE AND DISABLE ARE ABSOLUTE. A toggle is not safe to retry, so the second call must
/// leave the task where the first one put it.
#[test]
fn enable_and_disable_are_absolute_not_a_toggle() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");

    let off = run_verb(&reg, &["--disable", "sched-op-1"]);
    assert_eq!((off.state, off.changed), ("done", true));
    assert!(!on_disk(&reg)[0].enabled);

    let again = run_verb(&reg, &["--disable", "sched-op-1"]);
    assert_eq!((again.state, again.changed), ("done", false));
    assert_eq!(exit_code(&again), 0);
    assert!(
        !on_disk(&reg)[0].enabled,
        "a retried disable did NOT turn it back on"
    );

    let on = run_verb(&reg, &["--enable", "sched-op-1"]);
    assert!(on.changed);
    assert!(on_disk(&reg)[0].enabled);
}

/// TRAP 3: THE WRITE IS BOUND TO WHAT THE PERSON SAW. A caller over ssh cannot share this host's
/// lock, so the comparison happens HERE, under it, and a stale edit is refused rather than
/// overwriting a change the caller never read.
#[test]
fn a_stale_edit_is_refused_and_writes_nothing() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    let seen = on_disk(&reg).remove(0);
    // Somebody else changes the task between the read and the write.
    run_verb(
        &reg,
        &[
            "--edit",
            "sched-op-1",
            "--expect",
            &expectation(&seen),
            "--task",
            "the task the other dashboard wants",
        ],
    );

    let stale = run_verb(
        &reg,
        &[
            "--edit",
            "sched-op-1",
            "--expect",
            &expectation(&seen),
            "--at",
            "11:00",
        ],
    );
    assert_eq!(stale.state, "failed");
    assert_eq!(exit_code(&stale), 1);
    let after = on_disk(&reg).remove(0);
    assert_eq!(
        after.task, "the task the other dashboard wants",
        "the other dashboard's change SURVIVED"
    );
    assert_eq!(after.cron, "0 9 * * *", "and the stale rule never landed");
}

/// AND A WRITE WHOSE REPLY WAS LOST IS ANSWERED BY ITS OWN OUTCOME. Repeating the SAME edit — the
/// same `--expect` and the same overrides — finds the change already on disk and says so, rather
/// than refusing it as stale.
///
/// Measured by a far host cutting ssh on a real fleet: the edit HAD landed, and the retry answered
/// "has changed since you read it; read it again and repeat the change" — true, safe, and blaming
/// another writer for the caller's own write. `--expect` is for catching a LOST UPDATE, and "what I
/// asked for is already there" is not one.
#[test]
fn an_edit_repeated_after_a_lost_reply_is_already_there_rather_than_stale() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    let seen = on_disk(&reg).remove(0);
    let argv = [
        "--edit",
        "sched-op-1",
        "--expect",
        &expectation(&seen),
        "--at",
        "11:00",
    ];

    let first = run_verb(&reg, &argv);
    assert_eq!((first.state, first.changed), ("done", true));

    // The same command again, as a caller whose reply never arrived sends it.
    let again = run_verb(&reg, &argv);

    assert_eq!(again.state, "done", "{}", again.detail);
    assert_eq!(exit_code(&again), 0, "a retry is not an error");
    assert!(!again.changed, "and it wrote nothing the second time");
    assert!(
        !again.detail.contains("has changed since you read it"),
        "{}",
        again.detail
    );
    assert_eq!(
        on_disk(&reg).remove(0).cron,
        "0 11 * * *",
        "the edit it asked for is what is on disk"
    );
}

/// A DELETED TASK STAYS DELETED. The create's replay record is the ENTRY itself, so once a delete
/// removed it a delayed duplicate create took the `None` arm and put the task back — and a
/// resurrected task FIRES on schedule.
///
/// `pmtui-codex` reproduced exactly this sequence on a scratch registry: all three calls exited 0
/// with `changed: true`, and the entry was back.
#[test]
fn a_delayed_duplicate_create_cannot_resurrect_a_deleted_task() {
    let (_d, reg, folder) = fixture();
    let created = create(&reg, &folder, "09:00", "sweep", "op-1");
    assert!(created.changed);
    let seen = on_disk(&reg).remove(0);

    let gone = run_verb(
        &reg,
        &["--delete", "sched-op-1", "--expect", &expectation(&seen)],
    );
    assert!(gone.changed, "{}", gone.detail);
    assert!(on_disk(&reg).is_empty());

    // The original create, arriving late — identical arguments, as a retry sends them.
    let again = create(&reg, &folder, "09:00", "sweep", "op-1");

    assert_eq!(again.state, "failed", "{}", again.detail);
    assert!(!again.changed);
    assert!(
        again.detail.contains("created and then deleted")
            && again.detail.contains("use a new --op-id"),
        "{}",
        again.detail
    );
    assert!(
        on_disk(&reg).is_empty(),
        "the task the human deleted is still gone"
    );
}

/// AND THE RECORD IS BOUNDED, so a long-lived fleet's schedules file cannot grow without end. A
/// repeated delete of one id moves it rather than keeping copies, or repeating one delete would
/// evict the record of every other.
#[test]
fn the_deletion_record_is_bounded_and_holds_one_entry_per_id() {
    use agent_manager::scheduler::{REMEMBERED_DELETIONS, Schedules};

    let mut s = Schedules::default();
    for i in 0..REMEMBERED_DELETIONS + 10 {
        s.remember_deletion(format!("sched-{i}"));
    }
    assert_eq!(s.deleted.len(), REMEMBERED_DELETIONS);
    assert_eq!(
        s.deleted.first().map(String::as_str),
        Some("sched-10"),
        "the oldest went, not the newest"
    );

    let mut repeated = Schedules::default();
    repeated.remember_deletion("a".into());
    repeated.remember_deletion("b".into());
    repeated.remember_deletion("a".into());
    assert_eq!(repeated.deleted, vec!["b".to_string(), "a".to_string()]);
}

#[test]
fn a_stale_delete_is_refused_and_writes_nothing() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    let seen = on_disk(&reg).remove(0);
    run_verb(&reg, &["--disable", "sched-op-1"]);

    let out = run_verb(
        &reg,
        &["--delete", "sched-op-1", "--expect", &expectation(&seen)],
    );
    assert_eq!(exit_code(&out), 1);
    assert_eq!(
        on_disk(&reg).len(),
        1,
        "an entry somebody else changed is NOT deleted under a stale read"
    );
}

/// And a delete against what the entry still holds removes exactly that one.
#[test]
fn a_delete_that_matches_what_was_seen_removes_the_task() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    create(&reg, &folder, "10:00", "the other one", "op-2");
    let seen = on_disk(&reg).remove(0);

    let out = run_verb(
        &reg,
        &["--delete", "sched-op-1", "--expect", &expectation(&seen)],
    );
    assert_eq!((out.state, out.changed), ("done", true));
    assert_eq!(out.detail, "sched-op-1: deleted");
    assert_eq!(
        on_disk(&reg)
            .iter()
            .map(|e| e.id.clone())
            .collect::<Vec<_>>(),
        ["sched-op-2"],
    );
}

/// The write lands when the entry is still what the caller read, and an edit to the values it
/// already holds is already-in-that-state rather than a second write.
#[test]
fn an_edit_that_matches_what_was_seen_lands() {
    let (_d, reg, folder) = fixture();
    let other = Path::new(&folder).parent().unwrap().join("elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    let seen = on_disk(&reg).remove(0);

    let out = run_verb(
        &reg,
        &[
            "--edit",
            "sched-op-1",
            "--expect",
            &expectation(&seen),
            "--at",
            "10:30",
            "--task",
            "sweep twice",
            "--folder",
            other.to_str().unwrap(),
        ],
    );
    assert_eq!((out.state, out.changed), ("done", true));
    assert!(out.detail.contains("30 10 * * *"), "{}", out.detail);
    let after = on_disk(&reg).remove(0);
    assert_eq!(
        (after.cron.as_str(), after.task.as_str()),
        ("30 10 * * *", "sweep twice")
    );
    assert_eq!(after.folder, std::fs::canonicalize(&other).unwrap());

    let noop = run_verb(
        &reg,
        &[
            "--edit",
            "sched-op-1",
            "--expect",
            &expectation(&after),
            "--at",
            "10:30",
        ],
    );
    assert_eq!((noop.state, noop.changed), ("done", false));
}

/// A verb naming an entry this host does not hold will not work by retrying.
#[test]
fn a_verb_for_an_unknown_entry_is_terminal() {
    let (_d, reg, _folder) = fixture();
    assert_eq!(exit_code(&run_verb(&reg, &["--enable", "sched-gone"])), 1);
    let seen = ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-gone".into(),
        folder: "/tmp".into(),
        cron: "0 0 * * *".into(),
        task: "x".into(),
        agent: None,
        model: None,
        enabled: true,
    };
    assert_eq!(
        exit_code(&run_verb(
            &reg,
            &["--delete", "sched-gone", "--expect", &expectation(&seen)]
        )),
        1
    );
    assert_eq!(
        exit_code(&run_verb(
            &reg,
            &[
                "--edit",
                "sched-gone",
                "--expect",
                &expectation(&seen),
                "--at",
                "09:00"
            ]
        )),
        1
    );
}

/// TRAP 4: THIS MACHINE INTERPRETS THE TASK. `HH:MM` is this host's local time of day, and the
/// folder is validated and completed HERE, because a caller cannot confirm a path that exists only
/// on its own machine.
#[test]
fn this_host_interprets_the_time_and_the_folder() {
    let (_d, reg, folder) = fixture();
    // A folder named through a parent link resolves to the real one HERE.
    let indirect = format!("{folder}/../work");
    let out = create(&reg, &indirect, "09:15", "sweep", "op-1");
    assert_eq!(out.state, "done");
    let entry = on_disk(&reg).remove(0);
    assert_eq!(
        entry.cron, "15 9 * * *",
        "--at HH:MM is sugar for a daily rule"
    );
    assert_eq!(entry.folder, std::fs::canonicalize(&folder).unwrap());

    // A folder that does not exist here is refused, and no entry is written for it.
    let missing = create(
        &reg,
        "/nonexistent/pmtui-test/nowhere",
        "09:00",
        "x",
        "op-2",
    );
    assert_eq!(missing.state, "failed");
    assert_eq!(exit_code(&missing), 1);
    assert!(
        missing.detail.contains("not a folder"),
        "{}",
        missing.detail
    );
    assert_eq!(on_disk(&reg).len(), 1);
}

/// TRAP 5: SAVING A TASK IS NOT A SUPERVISOR RUNNING. The two facts are reported apart, and a pmd
/// that could not start never fails a write that landed.
#[test]
fn a_failed_pmd_start_never_fails_a_committed_write() {
    let (_d, reg, folder) = fixture();
    let out = run_verb_with(
        &reg,
        &[
            "--create",
            "--folder",
            &folder,
            "--at",
            "09:00",
            "--task",
            "sweep",
            "--op-id",
            "op-1",
            "--start-pmd",
        ],
        &no_pmd,
    );
    assert_eq!(
        (out.state, out.changed, out.pmd_ready),
        ("done", true, false),
        "the task is saved and nothing will fire it"
    );
    assert_eq!(exit_code(&out), 0);
    assert!(
        out.detail.contains("pmd could not be started"),
        "{}",
        out.detail
    );
    assert!(
        !out.detail.contains("no pmd runs here"),
        "and the reason is named ONCE, not twice: {}",
        out.detail
    );
    assert_eq!(on_disk(&reg).len(), 1);
}

/// SAVED IS NOT RUNNING, AND THE PLAIN TEXT SAYS SO TOO. `render` prints `detail` ALONE without
/// `--json`, so a create on a host with no pmd read "scheduled daily at 09:00" and stopped there —
/// while the document beside it said `pmd_ready: false`. A far host lost a test run to exactly that.
#[test]
fn a_task_saved_where_nothing_will_fire_it_says_so_without_json() {
    let (_d, reg, folder) = fixture();
    let out = create(&reg, &folder, "09:00", "sweep", "op-1");

    assert_eq!(
        (out.state, out.changed, out.pmd_ready),
        ("done", true, false),
        "no pmd holds this temp registry's lease"
    );
    assert!(
        render(&out, false).contains("no pmd runs here"),
        "{}",
        render(&out, false)
    );
    // AND A WRITE THAT LEAVES ITS OWN TASK OFF DOES NOT SAY IT: there is nothing of this edit's to
    // fire, so a missing supervisor is not a fact about it. A delete says nothing either.
    let off = run_verb(&reg, &["--disable", "sched-op-1"]);
    assert_eq!(off.state, "done");
    assert!(!off.detail.contains("no pmd runs here"), "{}", off.detail);
}

/// And a pmd that DID start is reported as ready, on the same write.
#[test]
fn a_started_pmd_is_reported_beside_the_write() {
    let (_d, reg, folder) = fixture();
    let started = |_: &Path, _: &str| -> crate::daemonctl::DaemonEnsure {
        crate::daemonctl::DaemonEnsure::Started
    };
    let out = run_verb_with(
        &reg,
        &[
            "--create",
            "--folder",
            &folder,
            "--at",
            "09:00",
            "--task",
            "sweep",
            "--op-id",
            "op-1",
            "--start-pmd",
        ],
        &started,
    );
    assert!(out.changed && out.pmd_ready);
}

/// A START IS ONLY FOR A WRITE THAT LANDED AND LEFT A TASK ON. A refusal starts nothing, and
/// neither does a write that leaves every task off: the dashboard's own save makes the same two
/// checks (`App::write_schedules`).
#[test]
fn a_start_waits_for_a_committed_write_that_leaves_a_task_on() {
    let (_d, reg, folder) = fixture();
    let asked = std::cell::Cell::new(0);
    let counting = |_: &Path, _: &str| -> crate::daemonctl::DaemonEnsure {
        asked.set(asked.get() + 1);
        crate::daemonctl::DaemonEnsure::Started
    };
    create(&reg, &folder, "09:00", "sweep", "op-1");

    let refused = run_verb_with(&reg, &["--enable", "sched-gone", "--start-pmd"], &counting);
    assert_eq!(refused.state, "failed");
    assert_eq!(asked.get(), 0, "a refusal starts no daemon");

    let off = run_verb_with(&reg, &["--disable", "sched-op-1", "--start-pmd"], &counting);
    assert_eq!(off.state, "done");
    assert_eq!(asked.get(), 0, "and nothing is left to fire");

    let on = run_verb_with(&reg, &["--enable", "sched-op-1", "--start-pmd"], &counting);
    assert!(on.pmd_ready);
    assert_eq!(asked.get(), 1);
}

/// TRAP 6: EVERY WRITE GOES THROUGH THE SCHEDULES-FILE WRITE LEASE. A held lease means nothing was
/// committed, which is the one answer that says to ask again under the same arguments.
#[test]
fn a_held_write_lease_asks_again_and_writes_nothing() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    // `acquire_free_lease`, not a single-shot `try_acquire`: a sibling test's fork inherits every
    // open fd until it execs, so a lock that is genuinely free reads as held for that window.
    // Measured: this line failed 1 whole-suite run in 19 with `Ok(None)`, and 0 of 40 runs of this
    // group alone. See its doc comment in `tests/mod.rs`.
    let held = acquire_free_lease(&agent_manager::lease::write_lock_path(&schedules_path(
        &reg,
    )))
    .expect("the schedules write lock is this test's own tempdir path");

    let out = run_verb(&reg, &["--disable", "sched-op-1"]);
    assert_eq!(out.state, "busy");
    assert_eq!(exit_code(&out), 3);
    assert!(!out.changed);
    drop(held);
    assert!(on_disk(&reg)[0].enabled, "nothing was written");
}

/// AN UNOPENABLE LOCK FAILS CLOSED. Proceeding unlocked is the one outcome that loses another
/// dashboard's edit with nothing said about it.
#[test]
fn a_lock_that_cannot_be_opened_never_writes_unlocked() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");
    // A DIRECTORY where the lock file belongs, so it cannot be opened at all.
    let lock = agent_manager::lease::write_lock_path(&schedules_path(&reg));
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir_all(&lock).unwrap();

    let out = run_verb(&reg, &["--disable", "sched-op-1"]);
    assert_eq!(exit_code(&out), 3);
    assert!(on_disk(&reg)[0].enabled, "the task is untouched");
}

/// TRAP 7: A LIST NAMES THE REGISTRY IT READ EVEN WHEN IT IS EMPTY, because a caller offering a
/// host that has no task yet needs exactly that.
#[test]
fn an_empty_list_still_names_the_registry() {
    let (_d, reg, folder) = fixture();
    let empty = run_verb(&reg, &["--list"]);
    assert_eq!((empty.state, exit_code(&empty)), ("done", 0));
    assert_eq!(
        empty.registry.as_deref(),
        Some(reg.display().to_string().as_str())
    );
    assert_eq!(empty.entries.as_deref(), Some(&[][..]));
    assert_eq!(empty.detail, "0 scheduled tasks");

    create(&reg, &folder, "10:00", "second", "op-2");
    create(&reg, &folder, "09:00", "first", "op-1");
    let listed = run_verb(&reg, &["--list"]);
    let entries = listed
        .entries
        .expect("a list that could be read carries its entries");
    assert_eq!(
        entries.iter().map(|e| e.task.as_str()).collect::<Vec<_>>(),
        ["first", "second"],
        "in the tab's own order"
    );
    assert_eq!(listed.detail, "2 scheduled tasks");
    assert!(!listed.changed, "a read verb changes nothing");
}

/// A FILE THIS BUILD CANNOT READ IS NOT AN EMPTY LIST. The document carries no `entries` at all,
/// so a reader tells "no tasks" from "I could not read them".
#[test]
fn a_file_that_cannot_be_read_is_terminal_and_carries_no_entries() {
    let (_d, reg, folder) = fixture();
    std::fs::write(schedules_path(&reg), "not json").unwrap();
    let out = run_verb(&reg, &["--list"]);
    assert_eq!(exit_code(&out), 1);
    assert!(out.entries.is_none(), "absent, never empty");
    assert!(out.registry.is_some(), "and it still names what it read");

    // A write refuses too, rather than replacing a file it could not understand.
    let out = create(&reg, &folder, "09:00", "sweep", "op-1");
    assert_eq!(exit_code(&out), 1);
    assert_eq!(
        std::fs::read_to_string(schedules_path(&reg)).unwrap(),
        "not json"
    );
}

/// `--list` takes no lease, so the mutation never sees it. This pins the arm that answers a caller
/// that routed a read into the write path.
#[test]
fn the_mutation_refuses_a_read_verb() {
    let mut schedules = agent_manager::scheduler::Schedules::default();
    let applied = super::apply(&Verb::List, &mut schedules, None);
    assert!(matches!(applied, super::Applied::Refused(_)));
    assert!(schedules.entries.is_empty());
    // A read reports "read", as `session --audit` does, and never a word that sounds like a write.
    assert_eq!(Verb::List.past_tense(), "read");
}

/// `pmd_ready` IS THIS HOST'S OWN SUPERVISOR, read from the daemon lease a pmd holds for
/// `(registry, socket)`. `--socket` names it, because an ssh invocation has no `$TMUX`.
#[test]
fn a_running_pmd_is_reported_to_the_caller() {
    let (_d, reg, _folder) = fixture();
    assert_eq!(parsed(&["--list", "--socket", "mine"]).socket, "mine");

    let out = run_verb(&reg, &["--list", "--socket", "mine"]);
    assert!(!out.pmd_ready, "nothing holds the lease yet");

    let _held =
        agent_manager::lease::try_acquire(&agent_manager::lease::daemon_lock_path(&reg, "mine"))
            .unwrap()
            .unwrap();
    let out = run_verb(&reg, &["--list", "--socket", "mine"]);
    assert!(out.pmd_ready, "a held daemon lease is a supervisor running");
    // And the socket is read, not assumed: another server's lease is another server's.
    assert!(!run_verb(&reg, &["--list", "--socket", "other"]).pmd_ready);
}

/// `~` AND `~/…` ARE THIS HOST'S OWN, which is the point of completing the folder here:
/// `canonicalize` does not know either form. The twin of the dashboard form's expansion.
#[test]
fn a_tilde_folder_is_this_hosts_own_home() {
    let home = std::env::var_os("HOME").expect("the suite runs with a HOME");
    assert_eq!(crate::app::schedule::expand_home("~"), PathBuf::from(&home));
    assert_eq!(
        crate::app::schedule::expand_home("~/work"),
        PathBuf::from(&home).join("work")
    );
    assert_eq!(
        crate::app::schedule::expand_home("/absolute"),
        PathBuf::from("/absolute")
    );
}

/// A DOCUMENT THAT CANNOT BE SERIALIZED STILL NAMES THE COMMAND, because a caller that asked for
/// JSON parses stdout and an empty string tells it nothing. Reachable through a folder that is not
/// UTF-8, which serde refuses.
#[test]
fn a_document_that_cannot_be_serialized_still_names_the_command() {
    use std::os::unix::ffi::OsStringExt;
    let mut out = Output {
        tz_offset_secs: None,
        command: "schedule",
        verb: "list",
        id: String::new(),
        state: "done",
        changed: false,
        pmd_ready: false,
        detail: "1 scheduled task".into(),
        registry: None,
        last_runs: None,
        entries: Some(vec![ScheduleEntry {
            tz_offset_secs: None,
            id: "sched-1".into(),
            folder: PathBuf::from(std::ffi::OsString::from_vec(vec![0x66, 0xff])),
            cron: "0 0 * * *".into(),
            task: "x".into(),
            agent: None,
            model: None,
            enabled: true,
        }]),
    };
    assert!(render(&out, true).contains("\"command\": \"schedule\""));
    out.entries = None;
    let doc: serde_json::Value = serde_json::from_str(&render(&out, true)).expect("JSON");
    assert_eq!(doc["command"], "schedule");
}

/// `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default: `session`'s own precedence,
/// so a task is not written beside the wrong fleet's registry.
#[test]
fn the_registry_precedence_matches_session() {
    let args = parsed(&["--list"]);
    let from_env = super::run(
        &args,
        &ScheduleDeps {
            env: &|k| (k == "PMTUI_REGISTRY").then(|| "/nonexistent/env/registry.json".to_string()),
            default_registry: &|| PathBuf::from("/nonexistent/default/registry.json"),
            start_pmd: &no_pmd,
        },
    );
    assert_eq!(
        from_env.registry.as_deref(),
        Some("/nonexistent/env/registry.json")
    );
    // A RELATIVE value in the environment is ignored, exactly as `message` and `session` ignore it.
    let from_default = super::run(
        &args,
        &ScheduleDeps {
            env: &|_| Some("relative/registry.json".to_string()),
            default_registry: &|| PathBuf::from("/nonexistent/default/registry.json"),
            start_pmd: &no_pmd,
        },
    );
    assert_eq!(
        from_default.registry.as_deref(),
        Some("/nonexistent/default/registry.json")
    );
}

// ---- the whole command line, through `main`'s own dispatch -------------------------------

fn dispatch_schedule(line: &[&str]) -> (i32, String) {
    let mut waiter = crate::spawn_cli::ThreadWaiter::new();
    let mut spawn = crate::spawn_cli::SpawnDeps {
        env: &|_| None,
        clock: &agent_manager::clock::SystemClock,
        waiter: &mut waiter,
    };
    let message = crate::message_cli::MessageDeps {
        env: &|_| None,
        clock: &agent_manager::clock::SystemClock,
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::dispatch(
        crate::parse_action(&argv(line)),
        &mut |_| panic!("a schedule command must never open the dashboard"),
        &mut |_| panic!("a schedule command must never start a broker"),
        &mut spawn,
        &message,
        &mut out,
        &mut err,
    )
    .unwrap();
    let mut text = String::from_utf8(out).unwrap();
    text.push_str(&String::from_utf8(err).unwrap());
    (code, text)
}

/// THE HAPPY PATH, end to end: the verb runs, the document is printed, and the exit code is the
/// contract's own. No `--start-pmd`, so this host's daemon is probed and never started.
#[test]
fn a_schedule_verb_runs_through_the_dispatch() {
    let (_d, reg, folder) = fixture();
    let (code, text) = dispatch_schedule(&[
        "schedule",
        "--create",
        "--folder",
        &folder,
        "--at",
        "09:00",
        "--task",
        "sweep",
        "--op-id",
        "op-1",
        "--json",
        "--registry",
        &reg.display().to_string(),
    ]);
    assert_eq!(code, 0);
    assert!(text.contains("\"command\": \"schedule\""), "{text}");
    assert_eq!(on_disk(&reg).len(), 1);

    // A usage error keeps the discriminator, and the help form is not an error.
    let (code, text) = dispatch_schedule(&["schedule", "--wat", "--json"]);
    assert_eq!(code, 2);
    assert!(text.contains("\"command\": \"schedule\""), "{text}");
    let (code, text) = dispatch_schedule(&["schedule", "--help"]);
    assert_eq!(code, 0);
    assert!(text.contains("pmtui schedule"), "{text}");

    // WITH NO `--registry` the dispatch resolves this host's own, through the environment and then
    // the default. A READ, so the only claim made about the answer is that it is this surface's.
    let (_code, text) = dispatch_schedule(&["schedule", "--list", "--json"]);
    assert!(text.contains("\"command\": \"schedule\""), "{text}");
}

/// A ZONE WITH NO TIME TO BE A ZONE OF IS A USAGE ERROR. Silently ignoring it would let a caller
/// believe they set a zone that nothing applied — the same reason `--stop`, `--launched-on` and
/// `--expect-instance` refuse outside the verbs they qualify.
#[test]
fn a_tz_offset_without_a_time_is_a_usage_error() {
    let seen = ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-1".into(),
        folder: "/tmp".into(),
        cron: "0 9 * * *".into(),
        task: "sweep".into(),
        agent: None,
        model: None,
        enabled: true,
    };
    let out = rejected(&[
        "--edit",
        "sched-1",
        "--expect",
        &expectation(&seen),
        "--task",
        "new text",
        "--tz-offset",
        "25200",
    ]);
    assert_eq!(out.state, "usage_error");
    assert!(out.detail.contains("needs --at"), "{}", out.detail);

    // WITH a time it is accepted, so this is a precondition and not a ban.
    let ok = parsed(&[
        "--edit",
        "sched-1",
        "--expect",
        &expectation(&seen),
        "--at",
        "09:00",
        "--tz-offset",
        "25200",
    ]);
    assert!(matches!(
        ok.verb,
        Verb::Edit {
            tz_offset_secs: Some(25_200),
            ..
        }
    ));
}

// ---- cron ------------------------------------------------------------------------------

/// `--cron` AND `--at` REACH THE SAME FIELD, so the two spellings of a daily nine o'clock are one
/// entry on disk and `--expect` cannot argue with itself across them.
#[test]
fn at_and_cron_write_the_same_rule() {
    let Verb::Create { cron: from_at, .. } = parsed(&[
        "--create", "--folder", "/tmp", "--at", "09:00", "--task", "x", "--op-id", "o",
    ])
    .verb
    else {
        panic!("a create")
    };
    let Verb::Create {
        cron: from_cron, ..
    } = parsed(&[
        "--create",
        "--folder",
        "/tmp",
        "--cron",
        "0 9 * * *",
        "--task",
        "x",
        "--op-id",
        "o",
    ])
    .verb
    else {
        panic!("a create")
    };
    assert_eq!(from_at, from_cron, "--at 09:00 IS 0 9 * * *");
}

/// AN EXPRESSION IS KEPT AS TYPED. `Cron`'s canonical form expands `*/15` to `0,15,30,45`, and a
/// create that rewrote a human's text would also make every later `--expect` disagree with the rule
/// they are looking at.
#[test]
fn a_step_expression_is_stored_as_the_human_wrote_it() {
    let Verb::Create { cron, .. } = parsed(&[
        "--create",
        "--folder",
        "/tmp",
        "--cron",
        "*/15 9-17 * * mon-fri",
        "--task",
        "x",
        "--op-id",
        "o",
    ])
    .verb
    else {
        panic!("a create")
    };
    assert_eq!(cron, "*/15 9-17 * * mon-fri");
}

#[test]
fn at_and_cron_together_are_refused() {
    let out = rejected(&[
        "--create",
        "--folder",
        "/tmp",
        "--at",
        "09:00",
        "--cron",
        "0 9 * * *",
        "--task",
        "x",
        "--op-id",
        "o",
    ]);
    assert_eq!(exit_code(&out), 2);
    assert!(out.detail.contains("not both"), "{}", out.detail);
}

/// EACH REFUSAL IS ABOUT THE THING THE TEXT WAS TRYING TO BE. Whitespace is the discriminator: an
/// expression always has five fields with gaps, and a time never has any.
#[test]
fn a_mistyped_time_and_a_mistyped_expression_get_different_refusals() {
    let time = rejected(&[
        "--create", "--folder", "/tmp", "--at", "9am", "--task", "x", "--op-id", "o",
    ]);
    assert!(time.detail.contains("HH:MM"), "{}", time.detail);

    let expr = rejected(&[
        "--create", "--folder", "/tmp", "--cron", "0 9 * *", "--task", "x", "--op-id", "o",
    ]);
    assert!(expr.detail.contains("five"), "{}", expr.detail);
    assert!(
        !expr.detail.contains("HH:MM"),
        "a four-field expression is not a mistyped time: {}",
        expr.detail
    );
}

/// `--cron` IS REPORTED BY ITS OWN NAME when a verb does not take it, because a caller who never
/// typed `--at` must not be told about `--at`.
#[test]
fn a_cron_on_a_verb_that_does_not_take_it_is_named_as_cron() {
    let out = rejected(&["--delete", "sched-1", "--cron", "0 9 * * *"]);
    assert_eq!(exit_code(&out), 2);
    assert!(out.detail.contains("--cron"), "{}", out.detail);
    assert!(
        !out.detail.contains("--at"),
        "it was not --at that was given: {}",
        out.detail
    );
}

/// A ZONE STILL NEEDS A RULE TO BE THE ZONE OF, and the refusal now names both spellings.
#[test]
fn a_zone_without_a_rule_is_a_usage_error() {
    let expect = serde_json::to_string(&ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-1".into(),
        folder: PathBuf::from("/tmp"),
        cron: "0 9 * * *".into(),
        task: "x".into(),
        agent: None,
        model: None,
        enabled: true,
    })
    .unwrap();
    let out = rejected(&[
        "--edit",
        "sched-1",
        "--task",
        "x",
        "--tz-offset",
        "0",
        "--expect",
        &expect,
    ]);
    assert_eq!(exit_code(&out), 2);
    assert!(out.detail.contains("--cron"), "{}", out.detail);
}

/// A REFUSED WRITE LEAVES THE FILE EXACTLY AS IT FOUND IT, byte for byte.
///
/// REGRESSION, measured by `pmtui-codex` against the INSTALLED pre-cron v0.5.3 binary. A refused
/// `--edit` still serialized, so a legacy `at_sod` file became a `cron` file and that CLI answered
/// exit 1 "missing field at_sod" on its own registry — for a write it had just been told did not
/// happen. The same held for `Already`, where a retry rewrote the file it was reporting as unchanged.
#[test]
fn a_refused_or_noop_write_does_not_touch_the_file() {
    let (_d, reg, folder) = fixture();
    let legacy = r#"{"entries":[{"id":"sched-a","folder":"FOLDER","at_sod":32400,"task":"sweep","enabled":true}]}"#
        .replace("FOLDER", &folder.replace('\\', "\\\\"));
    std::fs::write(schedules_path(&reg), &legacy).expect("seed a legacy file");

    // A STALE --expect is refused, and the bytes must be the ones seeded.
    let stale = serde_json::to_string(&ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-a".into(),
        folder: PathBuf::from(&folder),
        cron: "0 11 * * *".into(),
        task: "something else".into(),
        agent: None,
        model: None,
        enabled: true,
    })
    .unwrap();
    let refused = run_verb(
        &reg,
        &["--edit", "sched-a", "--expect", &stale, "--task", "late"],
    );
    assert_eq!(exit_code(&refused), 1, "{}", refused.detail);
    assert_eq!(
        std::fs::read_to_string(schedules_path(&reg)).expect("still there"),
        legacy,
        "a refused edit rewrote the file"
    );

    // AND `Already` writes nothing either: disabling a task that is already off.
    run_verb(&reg, &["--disable", "sched-a"]);
    let after_first = std::fs::read_to_string(schedules_path(&reg)).expect("written once");
    let again = run_verb(&reg, &["--disable", "sched-a"]);
    assert_eq!(exit_code(&again), 0, "{}", again.detail);
    assert!(!again.changed, "the second disable changed nothing");
    assert_eq!(
        std::fs::read_to_string(schedules_path(&reg)).expect("still there"),
        after_first,
        "a no-op disable rewrote the file"
    );
}

/// WHAT A PRE-CRON BUILD READS BACK. The file this build writes for a plain daily rule still carries
/// `at_sod`, so an older pmtui or pmd on the same registry keeps working.
#[test]
fn a_written_daily_rule_stays_readable_by_the_old_field() {
    let (_d, reg, folder) = fixture();
    let out = create(&reg, &folder, "09:00", "sweep", "op-1");
    assert_eq!(out.state, "done");

    // The file is written pretty-printed, so match on the key and value rather than on spacing.
    let raw = std::fs::read_to_string(schedules_path(&reg)).expect("written");
    let packed: String = raw.split_whitespace().collect();
    assert!(packed.contains(r#""at_sod":32400"#), "{raw}");
    assert!(packed.contains(r#""cron":"09***""#), "{raw}");
}

/// A LIST CARRIES WHAT EACH TASK'S LAST RUN CAME TO, beside the entries rather than inside them.
///
/// A reader on another machine has no other way to learn whether a task has ever worked: a job that
/// SUCCEEDS is retired, which deletes its row and its transcript, so the receipt this reads is all
/// that outlives it.
///
/// IT MUST NOT BE A FIELD ON `ScheduleEntry`. That struct is the on-disk shape and
/// `--edit --expect <entry JSON>` compares it VERBATIM against what the far host holds, so a field
/// added to it would refuse every optimistic edit against an older host — and would be written into
/// the schedules file as well. The assertion below pins the separation, not just the content.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
#[test]
fn a_list_reports_each_tasks_last_run_beside_the_entries_not_inside_them() {
    use agent_manager::spawn::{JobOutcome, JobResult, ReceiptState, SpawnReceipt};
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep the failures", "op-1");
    let id = on_disk(&reg)[0].id.clone();

    // A TASK THAT HAS NEVER FIRED HAS NO KEY, rather than a null.
    let fresh = run_verb(&reg, &["--list"]);
    assert_eq!(
        fresh.last_runs.as_ref().map(|m| m.len()),
        Some(0),
        "the map is there and empty: a task with no run reports nothing"
    );

    let occurrence = 1_700_000_000;
    let mut state = agent_manager::scheduler::SchedulerState::default();
    state.fired_at.insert(id.clone(), occurrence);
    agent_manager::state::write_json_atomic(&agent_manager::scheduler::state_path(&reg), &state)
        .unwrap();
    let requests =
        agent_manager::spawn::requests_dir(&agent_manager::scheduler::request_root(&reg));
    std::fs::create_dir_all(&requests).unwrap();
    agent_manager::spawn::write_receipt(
        &requests,
        &SpawnReceipt {
            schema_version: agent_manager::spawn::SCHEMA_VERSION,
            request_id: agent_manager::scheduler::occurrence_id_for(&id, occurrence),
            state: ReceiptState::Failed,
            claimed_by: None,
            session: None,
            launch_state: None,
            error: None,
            next_action: None,
            args_hash: None,
            kind: agent_manager::registry::LaunchKind::Job,
            result: Some(JobResult {
                outcome: JobOutcome::Failed,
                summary: "the build would not configure".into(),
                detail: None,
            }),
            work: None,
            updated_at: 1_700_000_900,
        },
    )
    .unwrap();

    let listed = run_verb(&reg, &["--list"]);
    let runs = listed.last_runs.expect("a readable list carries the map");
    let run = runs.get(&id).expect("the task that fired has a key");
    assert_eq!(run.state, ReceiptState::Failed);
    assert_eq!(
        run.summary.as_deref(),
        Some("the build would not configure")
    );
    assert_eq!(
        run.occurrence, occurrence,
        "dated by the firing it was for, not by when the receipt was written"
    );

    // AND THE ENTRY ITSELF IS UNTOUCHED, which is what keeps `--expect` working across builds.
    let entry = &listed.entries.as_ref().expect("entries")[0];
    assert_eq!(
        serde_json::to_value(entry).unwrap(),
        serde_json::to_value(&on_disk(&reg)[0]).unwrap(),
        "an entry on the wire is byte-for-byte the entry on disk"
    );
}

// ---- the engine and the model ----------------------------------------------------------

/// `--agent` AND `--model` BELONG TO BOTH WRITE VERBS, and reach the entry on disk. The scheduler
/// passes them to the spawn request, so this is the whole path from a far caller to the child.
#[test]
fn an_engine_and_a_model_are_created_and_then_edited() {
    let (_d, reg, folder) = fixture();
    let out = run_verb(
        &reg,
        &[
            "--create",
            "--folder",
            &folder,
            "--at",
            "09:00",
            "--task",
            "sweep",
            "--op-id",
            "op-1",
            "--agent",
            "codex",
            "--model",
            "gpt-5-codex",
        ],
    );
    assert_eq!(exit_code(&out), 0, "{out:?}");
    let saved = &on_disk(&reg)[0];
    assert_eq!(saved.agent, Some(agent_manager::registry::Engine::Codex));
    assert_eq!(saved.model.as_deref(), Some("gpt-5-codex"));

    // AN EDIT THAT NAMES ONLY THE ENGINE LEAVES EVERY OTHER FIELD, including the model.
    let out = run_verb(
        &reg,
        &[
            "--edit",
            &saved.id,
            "--expect",
            &expectation(saved),
            "--agent",
            "claude",
        ],
    );
    assert_eq!(exit_code(&out), 0, "{out:?}");
    assert!(out.changed);
    let saved = &on_disk(&reg)[0];
    assert_eq!(saved.agent, Some(agent_manager::registry::Engine::Claude));
    assert_eq!(
        saved.model.as_deref(),
        Some("gpt-5-codex"),
        "a flag that was not given changes nothing"
    );
    assert_eq!(saved.cron, "0 9 * * *");
    assert_eq!(saved.task, "sweep");
}

/// A TASK THAT NAMES NEITHER SAVES NEITHER, so an existing file keeps its shape and an older
/// reader sees no new key. → `docs/decisions.md`, "an old build refuses the whole list".
#[test]
fn a_create_with_no_engine_saves_no_engine() {
    let (_d, reg, folder) = fixture();
    create(&reg, &folder, "09:00", "sweep", "op-1");

    let saved = &on_disk(&reg)[0];
    assert_eq!(saved.agent, None);
    assert_eq!(saved.model, None);
    let json = serde_json::to_string(saved).unwrap();
    assert!(!json.contains("agent"), "{json}");
    assert!(!json.contains("model"), "{json}");
}

/// AN ENGINE THIS BUILD DOES NOT HAVE IS A USAGE ERROR, in `spawn`'s own words and under the same
/// exit code 2 — the two surfaces share `spawn_cli::parse_agent`, so they cannot accept two
/// different sets of names.
#[test]
fn an_unknown_engine_name_is_a_usage_error() {
    for words in [
        vec![
            "--create", "--folder", "/tmp", "--at", "09:00", "--task", "sweep", "--op-id", "op-1",
            "--agent", "gemini",
        ],
        vec!["--edit", "sched-1", "--agent", "gemini"],
    ] {
        let out = rejected(&words);
        assert_eq!(exit_code(&out), 2, "{out:?}");
        assert!(
            out.detail.contains("--agent must be claude or codex"),
            "{}",
            out.detail
        );
    }
}

/// NEITHER FLAG BELONGS TO A VERB THAT CANNOT READ IT, and `--agent` on its own is enough to make
/// an `--edit` a change rather than a no-op request.
#[test]
fn the_engine_flags_belong_only_to_create_and_edit() {
    for verb in [
        vec!["--delete", "sched-1", "--agent", "codex"],
        vec!["--enable", "sched-1", "--model", "opus"],
        vec!["--list", "--agent", "codex"],
    ] {
        let out = rejected(&verb);
        assert_eq!(exit_code(&out), 2, "{out:?}");
        assert!(
            out.detail.contains("does not belong with"),
            "{}",
            out.detail
        );
    }
    // The "at least one field" gate counts them, so `--edit --model` alone is accepted by `parse`.
    let seen = ScheduleEntry {
        tz_offset_secs: None,
        id: "sched-1".into(),
        folder: "/tmp".into(),
        cron: "0 9 * * *".into(),
        task: "sweep".into(),
        agent: None,
        model: None,
        enabled: true,
    };
    let parsed = parsed(&[
        "--edit",
        "sched-1",
        "--model",
        "opus",
        "--expect",
        &expectation(&seen),
    ]);
    assert!(matches!(parsed.verb, Verb::Edit { .. }));
}
