//! `pmtui session` — parsing, the exit-code families, and the version-skew contract.

use agent_manager::state::Tier;

use super::{Args, Output, Verb, exit_code, parse, render, usage};

fn parsed(words: &[&str]) -> Args {
    let argv: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    parse(&argv).expect("parses").expect("not the help form")
}

fn rejected(words: &[&str]) -> Output {
    let argv: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    parse(&argv).expect_err("is a usage error")
}

#[test]
fn each_verb_parses() {
    assert_eq!(parsed(&["--id", "a", "--pause"]).verb, Verb::Pause);
    assert_eq!(parsed(&["--id", "a", "--resume"]).verb, Verb::Resume);
    assert_eq!(
        parsed(&["--id", "a", "--rename", "The Build"]).verb,
        Verb::Rename("The Build".into())
    );
    assert_eq!(
        parsed(&["--id", "a", "--tier", "autopilot"]).verb,
        Verb::SetTier(Tier::Autopilot)
    );
    assert_eq!(
        parsed(&["--id", "a", "--tier", "standard"]).verb,
        Verb::SetTier(Tier::Standard)
    );
}

/// A duration goes through the SAME parser the dashboard's cadence field uses, so `30m` means the
/// same thing on both surfaces.
#[test]
fn a_cadence_accepts_the_dashboards_own_durations() {
    assert_eq!(
        parsed(&["--id", "a", "--cadence", "30m"]).verb,
        Verb::SetCadence(1800)
    );
    assert_eq!(
        parsed(&["--id", "a", "--cadence", "90"]).verb,
        Verb::SetCadence(90)
    );
}

/// TWO VERBS IS A USAGE ERROR, not last-one-wins: "pause and also resume" has no safe reading.
#[test]
fn two_verbs_are_refused() {
    let out = rejected(&["--id", "a", "--pause", "--resume"]);
    assert_eq!(out.state, "usage_error");
    assert_eq!(exit_code(&out), 2);
}

#[test]
fn a_missing_id_or_verb_is_a_usage_error() {
    assert_eq!(exit_code(&rejected(&["--pause"])), 2);
    assert_eq!(exit_code(&rejected(&["--id", "a"])), 2);
    assert_eq!(exit_code(&rejected(&["--id"])), 2);
    assert_eq!(exit_code(&rejected(&["--id", "a", "--tier"])), 2);
    assert_eq!(exit_code(&rejected(&["--id", "a", "--tier", "turbo"])), 2);
    assert_eq!(exit_code(&rejected(&["--id", "a", "--pause", "--wat"])), 2);
}

#[test]
fn help_is_not_an_error() {
    let argv = vec!["--help".to_string()];
    assert!(parse(&argv).expect("help parses").is_none());
}

/// THE EXIT-CODE CONTRACT. A caller branches on these, so each family is pinned.
#[test]
fn the_exit_code_families_are_fixed() {
    for (state, code) in [("done", 0), ("busy", 3), ("failed", 1), ("usage_error", 2)] {
        let out = Output {
            command: "session",
            verb: "pause",
            id: "a".into(),
            state,
            changed: false,
            audit: None,
            completion: None,
            steering: None,
            jobs: None,
            job_log: None,
            detail: String::new(),
        };
        assert_eq!(exit_code(&out), code, "{state}");
    }
}

/// THE VERSION-SKEW DISCRIMINATOR. `command` must be on EVERY document, including a usage error,
/// because a new build's usage error exits 2 exactly as an old build's "unknown argument" does.
/// Without this field the caller cannot tell "that host needs an update" from "I typed it wrong",
/// and telling them apart by error WORDING is the mistake `install.sh --check` already paid for.
#[test]
fn every_document_names_the_command() {
    let err = rejected(&["--id", "a", "--tier", "turbo"]);
    assert_eq!(err.command, "session");
    assert_eq!(usage("session", "x".into()).command, "session");

    // And it survives rendering, which is what the caller actually parses.
    let json = render(&err, true);
    let doc: serde_json::Value = serde_json::from_str(&json).expect("a usage error is still JSON");
    assert_eq!(doc["command"], "session");
}

/// `--json` prints a document; plain prints the one line a human reads.
#[test]
fn rendering_has_two_forms() {
    let out = Output {
        command: "session",
        verb: "pause",
        id: "alpha".into(),
        state: "done",
        changed: true,
        detail: "alpha: paused".into(),
        audit: None,
        completion: None,
        steering: None,
        jobs: None,
        job_log: None,
    };
    assert_eq!(render(&out, false), "alpha: paused");
    let doc: serde_json::Value = serde_json::from_str(&render(&out, true)).unwrap();
    assert_eq!(doc["changed"], true);
    assert_eq!(doc["verb"], "pause");
}

/// `--json` anywhere in argv turns the document on, as it does on the other two surfaces — so a
/// usage error can still answer in JSON.
#[test]
fn json_is_detected_anywhere() {
    assert!(parsed(&["--json", "--id", "a", "--pause"]).json);
    assert!(parsed(&["--id", "a", "--pause", "--json"]).json);
    assert!(!parsed(&["--id", "a", "--pause"]).json);
}

/// A VALUE FLAG MUST NOT SWALLOW THE NEXT FLAG. Measured on a real host: `--rename --json`
/// stored the literal name `"--json"` on a live registry, because the next token was taken on
/// sight. An empty name stays expressible, so refusing a `--` prefix costs nothing.
#[test]
fn a_value_flag_refuses_a_flag_shaped_value() {
    for words in [
        vec!["--id", "a", "--rename", "--json"],
        vec!["--id", "a", "--tier", "--json"],
        vec!["--id", "a", "--cadence", "--json"],
        vec!["--id", "--pause"],
    ] {
        let out = rejected(&words);
        assert_eq!(out.state, "usage_error", "{words:?}");
        assert_eq!(exit_code(&out), 2, "{words:?}");
    }
    // An EMPTY name is still accepted — it is how a label is cleared.
    assert_eq!(
        parsed(&["--id", "a", "--rename", ""]).verb,
        Verb::Rename(String::new())
    );
}

// ---- `run`: the verb actually performed, against a real temp registry -------------------

use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};

fn fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(ProjectEntry {
        instance_id: None,
        id: "alpha".into(),
        display_name: None,
        root,
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    });
    reg.save(&reg_path).unwrap();
    (dir, reg_path)
}

fn run_verb(reg: &std::path::Path, words: &[&str]) -> Output {
    let mut argv: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    argv.push("--registry".into());
    argv.push(reg.display().to_string());
    let args = parse(&argv).unwrap().unwrap();
    // `--registry` is always given here, so neither dep is consulted; they exist because the
    // struct requires them.
    let d = super::SessionDeps {
        env: &|_| None,
        default_registry: &|| std::path::PathBuf::from("/nonexistent/registry.json"),
        driver: &dead_driver,
        start_pmd: &no_pmd_start,
    };
    super::run(&args, &d)
}

/// No tmux at all: every session is dead and every send fails. The verbs `run_verb` exercises
/// never reach a pane, so this proves they do not.
fn dead_driver(_socket: &str) -> Box<dyn agent_manager::tmux::Driver> {
    Box::new(crate::tests::FakePane::default())
}

/// One verb through a SCRIPTED pane, for the two verbs that touch one.
fn run_verb_on(reg: &std::path::Path, words: &[&str], pane: crate::tests::FakePane) -> Output {
    let mut argv: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    argv.push("--registry".into());
    argv.push(reg.display().to_string());
    let args = parse(&argv).unwrap().unwrap();
    let make =
        move |_socket: &str| -> Box<dyn agent_manager::tmux::Driver> { Box::new(pane.clone()) };
    let d = super::SessionDeps {
        env: &|_| None,
        default_registry: &|| std::path::PathBuf::from("/nonexistent/registry.json"),
        driver: &make,
        start_pmd: &no_pmd_start,
    };
    super::run(&args, &d)
}

#[test]
fn pause_and_resume_change_the_registry() {
    let (_d, reg) = fixture();
    let out = run_verb(&reg, &["--id", "alpha", "--pause"]);
    assert_eq!((out.state, out.changed), ("done", true));
    assert_eq!(exit_code(&out), 0);
    assert!(!Registry::load(&reg).unwrap().projects[0].enabled);

    // The IDEMPOTENT repeat is still exit 0, with `changed: false` as the only difference.
    let again = run_verb(&reg, &["--id", "alpha", "--pause"]);
    assert_eq!((again.state, again.changed), ("done", false));
    assert_eq!(exit_code(&again), 0);

    let up = run_verb(&reg, &["--id", "alpha", "--resume"]);
    assert!(up.changed);
    assert!(Registry::load(&reg).unwrap().projects[0].enabled);
}

#[test]
fn rename_and_tier_and_cadence_run() {
    let (_d, reg) = fixture();
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--rename", "Build"]).state,
        "done"
    );
    assert_eq!(
        Registry::load(&reg).unwrap().projects[0]
            .display_name
            .as_deref(),
        Some("Build")
    );
    // A GOAL FIRST, because `--tier autopilot` now refuses without one — see
    // `autopilot_refuses_until_a_goal_exists_and_then_allows_it` for why that guard exists. This
    // assertion is about the dial verb running, not about the gate.
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--goal", "a direction"]).state,
        "done"
    );
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--tier", "autopilot"]).state,
        "done"
    );
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--cadence", "20m"]).state,
        "done"
    );
}

/// `--goal` WRITES `brief.md` ON THIS HOST, which is what makes the dashboard's `g` work on a
/// remote row: the prompt is local and the write is delegated here.
///
/// Reported by a human: turning autopilot on for a remote row armed the dial and then gave no way
/// to enter the goal, because `m` delegated `--tier` and `g` refused. See `docs/decisions.md`.
#[test]
fn goal_writes_the_brief_and_reports_already_there_the_second_time() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let brief = agent_manager::state::ProjectPaths::for_session(&root, "alpha").brief();

    let first = run_verb(&reg, &["--id", "alpha", "--goal", "ship the thing"]);
    assert_eq!((first.state, first.changed), ("done", true));
    assert_eq!(
        std::fs::read_to_string(&brief).unwrap().trim(),
        "ship the thing"
    );
    // IDEMPOTENT LIKE EVERY OTHER VERB HERE: already-in-that-state is exit 0, so a retry after a
    // dropped connection is not an error. `changed` is what tells the two apart — asserting only
    // `state` passed with `AlreadyThere` collapsed into `Changed`, which a review caught.
    let again = run_verb(&reg, &["--id", "alpha", "--goal", "ship the thing"]);
    assert_eq!((again.state, again.changed), ("done", false));
}

/// `--tier autopilot` REFUSES WITH NO GOAL ON DISK, and this host is the only one that can see
/// whether there is one.
///
/// The dashboard's own `m` has always refused that flip locally. The CLI did not, so a dashboard
/// on ANOTHER machine could arm autopilot over an empty `brief.md` — and that is the ordinary
/// case, not an edge one: a Standard session's intent goes into its launch Message, so its brief
/// is normally empty, the delegating composer cannot show the far goal, and an empty save
/// deliberately sends no `--goal`. TERMINAL, because retrying changes nothing until a goal exists.
/// Found by review after the first cut of the delegated goal claimed to have closed this.
#[test]
fn autopilot_refuses_until_a_goal_exists_and_then_allows_it() {
    let (_d, reg) = fixture();
    let refused = run_verb(&reg, &["--id", "alpha", "--tier", "autopilot"]);
    assert_eq!(refused.state, "failed", "no goal, no drive: {refused:?}");
    assert!(
        refused.detail.contains("needs a goal"),
        "and it says what to do: {:?}",
        refused.detail
    );
    // Standard is never gated — turning autopilot OFF needs no goal.
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--tier", "standard"]).state,
        "done"
    );
    // With a goal, the flip goes through, which is the order `submit_remote_goal` sends them in.
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--goal", "a direction"]).state,
        "done"
    );
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--tier", "autopilot"]).state,
        "done"
    );
}

/// AN EMPTY `--goal` IS A USAGE ERROR, not a silent keep. The dashboard's empty-save rule means
/// "leave it alone" because a human can see the field they cleared; over ssh an empty argument is
/// far more likely a shell that expanded to nothing, and reporting success for a write that did
/// not happen leaves a far session on a stale mandate.
#[test]
fn an_empty_goal_is_refused_rather_than_kept() {
    let out = parse(&[
        "--id".to_string(),
        "a".to_string(),
        "--goal".to_string(),
        "   ".to_string(),
    ]);
    match out {
        Err(o) => {
            assert_eq!(o.state, "usage_error");
            assert_eq!(
                o.command, "session",
                "the skew discriminator is always there"
            );
        }
        Ok(_) => panic!("an empty goal must not parse"),
    }
}

/// ARMING AUTOPILOT CLEARS THE PAUSE, the mirror of `pause` disarming autopilot.
///
/// `pause` writes BOTH switches, so after `p` a row is `enabled: false` AND Standard. The
/// dashboard's own `m` unpauses on its way into Autopilot; this surface did not, so a delegated
/// `m` on a paused remote row reported "autopilot on" over a row `Daemon`'s sweep skips on
/// `!p.enabled` before it ever reads the tier — nothing drove it and nothing said so. Found by a
/// repo-wide review of the commit that introduced the delegated goal.
#[test]
fn arming_autopilot_unpauses_the_row_and_disarming_does_not() {
    let (_d, reg) = fixture();
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--goal", "a direction"]).state,
        "done"
    );
    assert_eq!(run_verb(&reg, &["--id", "alpha", "--pause"]).state, "done");
    assert!(
        !Registry::load(&reg).unwrap().projects[0].enabled,
        "paused is the state under test"
    );

    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--tier", "autopilot"]).state,
        "done"
    );
    assert!(
        Registry::load(&reg).unwrap().projects[0].enabled,
        "a row the daemon skips is not `autopilot on`"
    );

    // AND THE REVERSE MUST NOT RESUME ANYTHING. Turning autopilot off is not a resume.
    assert_eq!(run_verb(&reg, &["--id", "alpha", "--pause"]).state, "done");
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--tier", "standard"]).state,
        "done"
    );
    assert!(
        !Registry::load(&reg).unwrap().projects[0].enabled,
        "disarming autopilot must leave a paused row paused"
    );
}

/// An unknown id is the TERMINAL family — polling will not make the row appear.
#[test]
fn an_unknown_id_exits_one() {
    let (_d, reg) = fixture();
    let out = run_verb(&reg, &["--id", "ghost", "--pause"]);
    assert_eq!(out.state, "failed");
    assert_eq!(exit_code(&out), 1);
    assert_eq!(out.command, "session", "even a failure names the surface");
}

/// An UNREADABLE registry is terminal too, and it must not be mistaken for an empty one.
#[test]
fn a_corrupt_registry_exits_one() {
    let dir = tempfile::tempdir().unwrap();
    let reg = dir.path().join("registry.json");
    std::fs::write(&reg, "{not json").unwrap();
    let out = run_verb(&reg, &["--id", "alpha", "--pause"]);
    assert_eq!(exit_code(&out), 1);
    assert!(out.detail.contains("could not read"), "{}", out.detail);
}

/// A verb needing the project ROOT cannot run on a row that is not there, and says so rather
/// than writing a config under a guessed path.
#[test]
fn a_root_bearing_verb_needs_the_row() {
    let (_d, reg) = fixture();
    let out = run_verb(&reg, &["--id", "ghost", "--tier", "autopilot"]);
    assert_eq!(exit_code(&out), 1);
}

/// REGISTRY PRECEDENCE: `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default. A
/// RELATIVE environment value is ignored rather than resolved against the agent's cwd — the same
/// rule `message` follows, so a session under another dashboard is not resolved in the wrong fleet.
#[test]
fn the_registry_precedence_matches_the_message_surface() {
    let (_d, reg) = fixture();
    let fallback = std::path::PathBuf::from("/fallback/registry.json");

    // 1. `--registry` wins over everything.
    let argv: Vec<String> = [
        "--id",
        "alpha",
        "--pause",
        "--registry",
        &reg.display().to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let args = parse(&argv).unwrap().unwrap();
    let env_abs = std::path::PathBuf::from("/env/registry.json");
    let d = super::SessionDeps {
        env: &|k| (k == "PMTUI_REGISTRY").then(|| env_abs.display().to_string()),
        default_registry: &move || fallback.clone(),
        driver: &dead_driver,
        start_pmd: &no_pmd_start,
    };
    assert_eq!(super::run(&args, &d).state, "done", "--registry was used");

    // 2. With no flag, an ABSOLUTE env value is used; 3. a RELATIVE one is ignored.
    let argv: Vec<String> = ["--id", "alpha", "--pause"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let args = parse(&argv).unwrap().unwrap();
    let reg2 = reg.clone();
    let d = super::SessionDeps {
        env: &|k| (k == "PMTUI_REGISTRY").then(|| reg2.display().to_string()),
        default_registry: &|| std::path::PathBuf::from("/nope/registry.json"),
        driver: &dead_driver,
        start_pmd: &no_pmd_start,
    };
    assert_eq!(super::run(&args, &d).state, "done", "absolute env was used");

    let reg3 = reg.clone();
    let d = super::SessionDeps {
        env: &|_| Some("relative/registry.json".to_string()),
        default_registry: &move || reg3.clone(),
        driver: &dead_driver,
        start_pmd: &no_pmd_start,
    };
    assert_eq!(
        super::run(&args, &d).state,
        "done",
        "a relative env value is ignored, so the default was used"
    );
}

#[test]
fn the_help_and_default_registry_are_available() {
    assert!(super::help().contains("--tier standard|autopilot"));
    assert!(super::help().contains("\"command\": \"session\""));
    assert!(super::default_registry().ends_with("registry.json"));
}

/// Every verb's past tense is rendered, including the empty-name case.
#[test]
fn every_verb_describes_itself() {
    let (_d, reg) = fixture();
    for (words, expect) in [
        (vec!["--id", "alpha", "--pause"], "paused"),
        (vec!["--id", "alpha", "--resume"], "resumed"),
        (vec!["--id", "alpha", "--rename", ""], "unnamed"),
        (vec!["--id", "alpha", "--rename", "X"], "named"),
        (vec!["--id", "alpha", "--tier", "standard"], "standard"),
        (vec!["--id", "alpha", "--cadence", "60"], "cadence"),
    ] {
        let out = run_verb(&reg, &words);
        assert!(
            out.detail.contains(expect),
            "{words:?} -> {:?} lacks {expect:?}",
            out.detail
        );
    }
}

// ---- the two verbs that touch a pane, through the injected driver ----------------------

/// `--remove --yes` ends the terminal, drops the row and reports `done`.
#[test]
fn remove_closes_the_session_for_good() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> idle");

    let out = run_verb_on(&reg, &["--id", "alpha", "--remove", "--yes"], pane.clone());
    assert_eq!((out.state, out.changed), ("done", true));
    assert_eq!(exit_code(&out), 0);
    assert_eq!(pane.terminated(), vec![session]);
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
}

/// `--launched-on` IS A MODIFIER ON `--remove`, like `--start-pmd` is on its three verbs: it
/// places a row whose records name no server, which only a removal reads, so on any other verb it
/// is a usage error rather than a flag that travels and does nothing. An EMPTY name is refused for
/// `--goal`'s reason — over ssh it is a shell that expanded to nothing, and an empty socket reads
/// as "nothing answered", so it would travel as a vouch and mean none.
#[test]
fn launched_on_qualifies_remove_and_nothing_else() {
    assert_eq!(
        parsed(&[
            "--id",
            "alpha",
            "--remove",
            "--yes",
            "--launched-on",
            "am-agent",
        ])
        .launched_on
        .as_deref(),
        Some("am-agent")
    );
    assert_eq!(parsed(&["--id", "alpha", "--pause"]).launched_on, None);
    for bad in [
        vec!["--id", "alpha", "--pause", "--launched-on", "am-agent"],
        vec!["--id", "alpha", "--remove", "--yes", "--launched-on", "  "],
    ] {
        let doc = rejected(&bad);
        assert_eq!(exit_code(&doc), 2);
        assert!(doc.detail.contains("--launched-on"), "{}", doc.detail);
    }
}

/// REMOVE IS DESTRUCTIVE, so over ssh it is confirmed in the arguments or it does not run.
#[test]
fn remove_without_yes_is_a_usage_error() {
    let doc = rejected(&["--id", "alpha", "--remove"]);
    assert_eq!(exit_code(&doc), 2);
    assert_eq!(doc.command, "session");
    assert!(doc.detail.contains("--yes"), "{}", doc.detail);
}

/// `--message` goes through the pane gate and reports `sent`.
#[test]
fn a_message_is_typed_into_the_pane() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> ");

    let out = run_verb_on(&reg, &["--id", "alpha", "--message", "ship it"], pane);
    assert_eq!(out.state, "done");
    assert!(out.detail.contains("sent"), "{}", out.detail);
}

/// A PANE THAT CANNOT TAKE IT IS THE RETRYABLE FAMILY: a human may detach, so the caller is told
/// to ask again rather than to give up.
#[test]
fn a_message_to_an_attached_session_is_busy() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live_attached(&session, "> ");

    let out = run_verb_on(&reg, &["--id", "alpha", "--message", "ship it"], pane);
    assert_eq!(out.state, "busy");
    assert_eq!(exit_code(&out), 3);
}

/// A DEAD PANE ON AN UNDRIVEN ROW IS SETTLED, not "ask again". Only a human's `Enter` opens an
/// agent for a Standard row, so no number of retries changes the answer — and this surface's exit
/// table says so ("1 | ... no agent that anything will start"). Every refusal used to map to the
/// 3 family, which told a caller to poll for ever. Found by a repo-wide review.
#[test]
fn a_message_to_a_standard_row_with_no_agent_is_terminal_not_retryable() {
    let (_d, reg) = fixture();
    let pane = crate::tests::FakePane::default();

    let out = run_verb_on(&reg, &["--id", "alpha", "--message", "ship it"], pane);
    assert_eq!(out.state, "failed", "{out:?}");
    assert_eq!(
        exit_code(&out),
        1,
        "nothing will start this agent, so retrying cannot help"
    );
    assert!(
        out.detail.contains("Enter"),
        "and the refusal names the way in: {}",
        out.detail
    );
}

/// BUT ON AN AUTOPILOT ROW IT IS RETRYABLE, because pmd starts the agent. The tier comes from the
/// session's own `config.json`; passing `None` to `pmd_drives_row` made `driven` a constant false,
/// so this surface asked the pane the wrong question and gave the wrong advice.
#[test]
fn a_message_to_an_autopilot_row_with_no_agent_is_retryable() {
    let (d, reg) = fixture();
    let root = d.path().join("proj");
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.config().parent().unwrap()).unwrap();
    agent_manager::state::write_json_atomic(
        &paths.config(),
        &agent_manager::state::Config {
            autonomy: agent_manager::state::Tier::Autopilot,
            step_timeout_s: 100,
            max_failures: 3,
            stuck_threshold: 3,
            coordinator_lease_s: 60,
            decider_engine: Engine::Claude,
            decider_model: None,
        },
    )
    .unwrap();
    let pane = crate::tests::FakePane::default();

    let out = run_verb_on(&reg, &["--id", "alpha", "--message", "ship it"], pane);
    assert_eq!(out.state, "busy", "{out:?}");
    assert_eq!(exit_code(&out), 3, "pmd will start it, so ask again");
    assert!(
        out.detail.contains("pmd"),
        "and the advice names who starts it: {}",
        out.detail
    );
}

/// A PAUSED AUTOPILOT ROW IS NOT DRIVEN BY ANYBODY. pmd skips a disabled row, so a dead pane
/// there is settled too — and the advice "pmd starts it" was a promise nobody would keep. The
/// first cut of this guard read the dial and not `enabled`, so a paused row still answered 3 for
/// ever. `restart` on this same surface already had the conjunct. Found by review.
#[test]
fn a_message_to_a_paused_autopilot_row_is_terminal() {
    let (d, reg) = fixture();
    let root = d.path().join("proj");
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.config().parent().unwrap()).unwrap();
    agent_manager::state::write_json_atomic(
        &paths.config(),
        &agent_manager::state::Config {
            autonomy: agent_manager::state::Tier::Autopilot,
            step_timeout_s: 100,
            max_failures: 3,
            stuck_threshold: 3,
            coordinator_lease_s: 60,
            decider_engine: Engine::Claude,
            decider_model: None,
        },
    )
    .unwrap();
    let mut registry = Registry::load(&reg).unwrap();
    registry.projects[0].enabled = false;
    registry.save(&reg).unwrap();

    let out = run_verb_on(
        &reg,
        &["--id", "alpha", "--message", "x"],
        crate::tests::FakePane::default(),
    );
    assert_eq!(out.state, "failed", "{out:?}");
    assert_eq!(
        exit_code(&out),
        1,
        "pmd skips a paused row, so retrying cannot help"
    );
}

/// AND A DEAD PANE (not merely an absent one) IS THE SAME FAMILY. `pane_dead` is the other half of
/// the predicate — a corpse pane under `remain-on-exit` still answers `is_alive` — and it was the
/// half no test reached, which is also the half where the two surfaces used to disagree.
#[test]
fn a_message_to_a_standard_row_whose_pane_is_a_corpse_is_terminal() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::corpse(&session, "> ");

    let out = run_verb_on(&reg, &["--id", "alpha", "--message", "x"], pane);
    assert_eq!(out.state, "failed", "{out:?}");
    assert_eq!(exit_code(&out), 1);
    assert!(
        out.detail.contains("exited"),
        "the refusal says the agent exited: {}",
        out.detail
    );
}

/// A WORKTREE THAT WILL NOT PRUNE keeps the session's state, which the document reports as
/// `changed: false` — the row went, but not everything the caller asked for.
#[test]
fn a_remove_that_keeps_state_is_reported_as_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let reg = dir.path().join("registry.json");
    let mut r = Registry::default();
    let mut row = ProjectEntry {
        instance_id: None,
        id: "alpha".into(),
        display_name: None,
        root: root.clone(),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    };
    // A launch record naming a BRANCH is what makes the row a worktree job.
    row.launch = Some(agent_manager::registry::LaunchRecord {
        server: None,
        request_id: "11111111-2222-3333-4444-555555555555".into(),
        args_hash: "h".into(),
        state: agent_manager::registry::LaunchState::Started,
        outcome: None,
        kind: agent_manager::registry::LaunchKind::Job,
        branch: Some("am/alpha".into()),
        base_commit: Some("abc1234".into()),
        land_target: None,
        // THIS SERVER, which is what the fake reports and what a row this build launched records.
        socket: Some("pm-test".into()),
    });
    r.projects.push(row);
    r.save(&reg).unwrap();
    // The worktree DIRECTORY exists but `root` is not a repository, so `git worktree remove`
    // fails — the "would not prune" case, which keeps the session's state.
    std::fs::create_dir_all(
        agent_manager::state::ProjectPaths::for_session(&root, "alpha")
            .state_dir()
            .join("worktree"),
    )
    .unwrap();

    let out = run_verb_on(
        &reg,
        &["--id", "alpha", "--remove", "--yes"],
        crate::tests::FakePane::default(),
    );
    assert_eq!((out.state, out.changed), ("done", false));
    assert!(
        Registry::load(&reg).unwrap().projects.is_empty(),
        "the row still went"
    );
}
// ---- the whole command line, through `main`'s own dispatch ----------------------------

/// `pmtui session …` through `main`'s dispatch: the arm that picks the renderer and the exit
/// code. `--registry` is always given, so neither the environment nor the default is consulted.
fn dispatch_session(line: &[&str]) -> (i32, String) {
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
        default_registry: &|| std::path::PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let argv: Vec<String> = line.iter().map(|w| w.to_string()).collect();
    let code = crate::dispatch(
        crate::parse_action(&argv),
        &mut |_| panic!("a session command must never open the dashboard"),
        &mut |_| panic!("a session command must never start a broker"),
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
/// contract's own.
#[test]
fn a_session_verb_runs_through_the_dispatch() {
    let (_d, reg) = fixture();
    let (code, text) = dispatch_session(&[
        "session",
        "--id",
        "alpha",
        "--pause",
        "--json",
        "--registry",
        &reg.display().to_string(),
    ]);
    assert_eq!(code, 0);
    assert!(text.contains("\"command\": \"session\""), "{text}");
    assert!(!Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A USAGE ERROR KEEPS THIS SURFACE'S SHAPE. It travels as its own Action, not wrapped in the
/// spawn-shaped `pmtui: … see --help` prose, because the whole point of the document is that a
/// caller can read it to tell an old host from a bad argument.
#[test]
fn a_session_usage_error_prints_its_own_document() {
    let (code, text) = dispatch_session(&["session", "--id", "alpha", "--nonsense", "--json"]);
    assert_eq!(code, 2);
    assert!(text.contains("\"command\": \"session\""), "{text}");
    assert!(
        !text.contains("see --help"),
        "not the spawn wrapper: {text}"
    );

    // Without `--json` the same error is the one line a human reads.
    let (code, text) = dispatch_session(&["session", "--id", "alpha", "--nonsense"]);
    assert_eq!(code, 2);
    assert!(text.contains("unknown argument"), "{text}");
}

/// `--help` is not an error.
#[test]
fn session_help_exits_zero_through_the_dispatch() {
    let (code, text) = dispatch_session(&["session", "--help"]);
    assert_eq!(code, 0);
    assert!(text.contains("one lifecycle action"), "{text}");
}

// ---- the remaining parse arms, each its own refusal -----------------------------------

/// Every argument that takes a value refuses a MISSING one, a repeated `--id` is an error rather
/// than last-one-wins, and an unknown tier names what it takes.
#[test]
fn each_argument_refuses_its_own_misuse() {
    for (words, expect) in [
        (vec!["--id", "a", "--id", "b", "--pause"], "twice"),
        (vec!["--id"], "a session id"),
        (vec!["--registry"], "a path"),
        (vec!["--socket"], "a tmux socket name"),
        (vec!["--rename"], "a name"),
        (vec!["--tier"], "standard or autopilot"),
        (vec!["--message"], "the message text"),
        (vec!["--cadence"], "seconds"),
        (vec!["--id", "a", "--tier", "turbo"], "not \"turbo\""),
        (vec!["--id", "a", "--cadence", "soon"], "needs a number"),
        (vec!["--mystery"], "unknown argument"),
    ] {
        let doc = rejected(&words);
        assert_eq!(doc.command, "session", "{words:?}");
        assert_eq!(exit_code(&doc), 2, "{words:?}");
        assert!(
            doc.detail.contains(expect),
            "{words:?} -> {:?} lacks {expect:?}",
            doc.detail
        );
    }
}

/// `--socket` reaches the parsed arguments, because an ssh invocation has no `$TMUX` to read it
/// from — which is how `message` finds its socket.
#[test]
fn the_socket_is_taken_from_the_arguments() {
    let args = parsed(&["--id", "a", "--pause", "--socket", "other"]);
    assert_eq!(args.socket, "other");
    // The default is the shared constant, not a second spelling of "pmd".
    assert_eq!(
        parsed(&["--id", "a", "--pause"]).socket,
        agent_manager::remote::DEFAULT_SOCKET
    );
}

/// The default registry is `$HOME/.config/pmd/registry.json`, and a machine with no `HOME`
/// answers a relative path rather than one rooted at `/`.
#[test]
fn the_default_registry_falls_back_without_a_home() {
    assert_eq!(
        super::registry_under(Some(std::ffi::OsStr::new("/home/me"))),
        std::path::PathBuf::from("/home/me/.config/pmd/registry.json")
    );
    assert_eq!(
        super::registry_under(None),
        std::path::PathBuf::from("registry.json")
    );
}

/// The production driver is built from the socket it is handed, which is the one thing a test can
/// assert about it without a tmux server.
#[test]
fn the_real_driver_is_built_from_the_socket() {
    let driver = super::real_driver("some-socket");
    assert_eq!(
        driver.is_alive("pm-nothing-here").ok(),
        Some(false),
        "no session by that name on a socket with no server"
    );
}

/// WITHOUT `--registry` the dispatch resolves one from the ENVIRONMENT, then the default. Driven
/// against an id no machine can have, so this only ever reads: the answer is "gone from the list"
/// on any registry it finds, which is the whole assertion.
#[test]
fn the_dispatch_resolves_a_registry_when_none_is_given() {
    let (code, text) = dispatch_session(&[
        "session",
        "--id",
        "pmtui-dispatch-env-probe-0000",
        "--pause",
        "--json",
    ]);
    assert_eq!(code, 1, "no such row: {text}");
    assert!(text.contains("\"command\": \"session\""), "{text}");
}

// ---- --answer, the verb a remote dashboard delegates its Answer overlay to -------------

/// `--stop` is not a verb of its own: it qualifies `--answer`, and may be given on either side.
#[test]
fn an_answer_takes_its_stop_in_either_order() {
    for words in [
        vec!["--id", "a", "--answer", "left", "--stop", "stop-1"],
        vec!["--id", "a", "--stop", "stop-1", "--answer", "left"],
    ] {
        let args = parsed(&words);
        assert_eq!(
            args.verb,
            Verb::Answer {
                stop: "stop-1".into(),
                text: "left".into()
            },
            "{words:?}"
        );
    }
}

/// AN ANSWER WITHOUT A QUESTION is a usage error — there is no "the open one" to guess at, and
/// guessing would settle the wrong decision.
#[test]
fn an_answer_without_a_stop_is_a_usage_error() {
    let doc = rejected(&["--id", "a", "--answer", "left"]);
    assert_eq!(exit_code(&doc), 2);
    assert!(doc.detail.contains("--stop"), "{}", doc.detail);
}

/// `--stop` on any other verb is a usage error rather than a flag that silently does nothing.
#[test]
fn a_stop_on_another_verb_is_a_usage_error() {
    let doc = rejected(&["--id", "a", "--pause", "--stop", "stop-1"]);
    assert_eq!(exit_code(&doc), 2);
    assert!(doc.detail.contains("only qualifies"), "{}", doc.detail);
}

/// The whole verb, against a session parked on a question: exit 0, and the detail names the stop.
#[test]
fn an_answer_settles_the_decision() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    let mut ledger = agent_manager::job::AgentLoopState::fresh(
        agent_manager::registry::Engine::Claude,
        Some(300),
        1000,
    );
    ledger.run = agent_manager::job::JobRun::Blocked {
        stop_ids: vec!["stop-1".into()],
        since: 1000,
    };
    ledger.open_stops = vec![crate::tests::open_stop(
        "stop-1",
        agent_manager::pmstate::StopKind::Ambiguity,
    )];
    agent_manager::job::save(&paths, &ledger).unwrap();

    let out = run_verb(
        &reg,
        &["--id", "alpha", "--answer", "left", "--stop", "stop-1"],
    );
    assert_eq!((out.state, out.changed), ("done", true));
    assert_eq!(exit_code(&out), 0);
    assert!(out.detail.contains("stop-1"), "{}", out.detail);

    // A SECOND answer to the same question is terminal, not retryable.
    let again = run_verb(
        &reg,
        &["--id", "alpha", "--answer", "left", "--stop", "stop-1"],
    );
    assert_eq!(
        exit_code(&again),
        0,
        "the stop is still open until a nudge clears it"
    );

    let missing = run_verb(&reg, &["--id", "alpha", "--answer", "x", "--stop", "ghost"]);
    assert_eq!(exit_code(&missing), 1);
}

/// The help names the verb, so an agent reading `--help` can find it.
#[test]
fn the_help_names_the_answer_verb() {
    let help = super::help();
    assert!(help.contains("--answer"), "{help}");
    assert!(help.contains("--stop"), "{help}");
}

/// THE VALUE GUARD TESTS FOR THIS SURFACE'S FLAGS, not for a leading dash.
///
/// It exists because `--rename --json` once stored the literal name `"--json"`. But three of
/// these arguments carry human prose delegated from the dashboard, and a dash test rejected
/// anything a human began with one: typing `--force a rebuild` into the composer on a remote row
/// answered `usage_error`, while the identical text on a local row was delivered.
#[test]
fn a_value_guard_catches_flags_and_lets_prose_through() {
    // Every flag this surface knows is still refused as a value.
    for flag in [
        "--json",
        "--id",
        "--registry",
        "--socket",
        "--yes",
        "--pause",
        "--resume",
        "--rename",
        "--tier",
        "--cadence",
        "--message",
        "--answer",
        "--stop",
        "--remove",
        "--help",
        "-h",
    ] {
        let doc = rejected(&["--id", "a", "--rename", flag]);
        assert_eq!(exit_code(&doc), 2, "{flag} should not become a name");
        assert!(doc.detail.contains("the flag"), "{flag}: {}", doc.detail);
    }

    // PROSE THAT STARTS WITH DASHES TRAVELS, for each of the three that carry it.
    for words in [
        vec!["--id", "a", "--message", "--force a rebuild"],
        vec!["--id", "a", "--rename", "--wip"],
        vec![
            "--id",
            "a",
            "--answer",
            "--no, use the other branch",
            "--stop",
            "s1",
        ],
    ] {
        let args = parse(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>())
            .unwrap_or_else(|doc| panic!("{words:?} refused: {}", doc.detail))
            .expect("parsed");
        let carried = match &args.verb {
            Verb::Message(t) | Verb::Rename(t) => t.clone(),
            Verb::Answer { text, .. } => text.clone(),
            other => panic!("{other:?}"),
        };
        assert!(carried.starts_with("--"), "{words:?} -> {carried:?}");
    }
}

/// A DELEGATED PAUSE WRITES ALL THREE and says what it could not finish. Only the registry half
/// is the outcome; a dial it could not turn off is appended, because the row is paused either way
/// and that half is the one that comes back by itself on the next resume.
#[test]
fn a_delegated_pause_reports_a_dial_it_could_not_turn_off() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    std::fs::write(paths.config(), "{not json").unwrap();

    let out = run_verb_on(
        &reg,
        &["--id", "alpha", "--pause"],
        crate::tests::FakePane::default(),
    );
    assert_eq!(
        (out.state, out.changed),
        ("done", true),
        "the row is paused"
    );
    assert!(
        out.detail.contains("autopilot could not be turned off"),
        "{}",
        out.detail
    );
    assert!(!Registry::load(&reg).unwrap().projects[0].enabled);
}

/// A pause ENDS THE AGENT'S PANE too, through the injected driver.
#[test]
fn a_delegated_pause_ends_the_pane() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> working");

    let out = run_verb_on(&reg, &["--id", "alpha", "--pause"], pane.clone());
    assert_eq!(out.state, "done");
    assert_eq!(pane.terminated(), vec![session], "the agent was stopped");
}

// ---- the two verbs that act on a terminal -------------------------------------------------
// These were shipped with no unit test at all, which is how an exit-0-with-a-dead-pane and a
// usage list that omitted them both got through. Every arm here is a line a caller branches on.

/// BOTH NEW VERBS PARSE, and neither takes a value.
#[test]
fn restart_and_fork_parse_and_take_no_value() {
    assert_eq!(parsed(&["--id", "a", "--restart"]).verb, Verb::Restart);
    assert_eq!(parsed(&["--id", "a", "--fork"]).verb, Verb::Fork);
    // Still one verb per invocation, and the list the refusal prints must NAME them — it listed
    // seven verbs while rejecting an eighth, which reads as "--restart is not a verb".
    let out = rejected(&["--id", "a", "--restart", "--fork"]);
    assert_eq!(exit_code(&out), 2);
    let said = render(&out, false);
    for verb in ["--restart", "--fork", "--answer"] {
        assert!(said.contains(verb), "{verb} is missing from {said}");
    }
}

/// A RESTART THAT COULD NOT START THE AGENT IS NOT `done`. The pane is ended first, so this is the
/// one verb whose failure arrives after the action is half taken — and reporting exit 0 told a
/// caller an agent was running when the pane was dead.
#[test]
fn a_restart_whose_launch_failed_is_not_reported_as_done() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> idle");
    pane.arm_launch_error(
        &session,
        agent_manager::tmux::LaunchError::NotOnPath("claude".into()),
    );
    let out = run_verb_on(&reg, &["--id", "alpha", "--restart"], pane.clone());
    assert_ne!(out.state, "done", "the agent is not running: {out:?}");
    assert_eq!(
        exit_code(&out),
        1,
        "an engine off PATH is not fixed by asking again"
    );
    assert!(out.detail.contains("could not start it"), "{}", out.detail);
    assert_eq!(
        out.command, "session",
        "the skew discriminator survives a failure"
    );
    assert_eq!(
        pane.terminated(),
        vec![session],
        "the pane really was ended"
    );
}

/// AND A LOST `driver.lock` RACE IS ASK-AGAIN, not a failure: something else is starting this
/// session right now, so the same call can simply be made again.
#[test]
fn a_restart_that_lost_the_start_race_is_retryable() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.daemon_dir()).unwrap();
    let _held = agent_manager::lease::try_acquire(&paths.daemon_dir().join("driver.lock"))
        .expect("lockable")
        .expect("free");
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> idle");
    let out = run_verb_on(&reg, &["--id", "alpha", "--restart"], pane);
    assert_eq!(exit_code(&out), 3, "{out:?}");
    assert_eq!(out.state, "busy");
}

/// A DRIVEN ROW WITH NO PMD REFUSES, and the refusal names what is missing. Nothing would read the
/// wake request, so killing the pane would leave the session dead.
#[test]
fn a_restart_of_an_autopilot_row_with_no_pmd_refuses_terminally() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    agent_manager::state::write_text_atomic(&paths.config(), "{\"autonomy\": \"autopilot\"}\n")
        .unwrap();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> idle");
    let out = run_verb_on(&reg, &["--id", "alpha", "--restart"], pane.clone());
    assert_eq!(exit_code(&out), 1, "{out:?}");
    assert!(out.detail.contains("no pmd is running"), "{}", out.detail);
    assert!(pane.terminated().is_empty(), "the agent was left alone");
}

/// A FORK OF A SOURCE WITH NO CONVERSATION refuses terminally, and says what to do about it.
#[test]
fn a_fork_with_nothing_to_branch_is_terminal() {
    let (_d, reg) = fixture();
    let out = run_verb(&reg, &["--id", "alpha", "--fork"]);
    assert_eq!(exit_code(&out), 1, "{out:?}");
    assert!(
        out.detail.contains("no conversation to fork"),
        "{}",
        out.detail
    );
    assert_eq!(out.verb, "fork");
}

/// NEITHER VERB WORKS ON A JOB ROW, and both say so terminally rather than acting.
#[test]
fn a_job_row_refuses_both_new_verbs() {
    let (_d, reg) = fixture();
    let mut registry = Registry::load(&reg).unwrap();
    registry.projects[0].launch = Some(agent_manager::registry::LaunchRecord {
        server: None,
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: agent_manager::registry::LaunchState::Started,
        outcome: None,
        kind: agent_manager::registry::LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    registry.save(&reg).unwrap();
    for verb in ["--restart", "--fork"] {
        let out = run_verb(&reg, &["--id", "alpha", verb]);
        assert_eq!(exit_code(&out), 1, "{verb}: {out:?}");
        assert!(out.detail.contains("job"), "{verb}: {}", out.detail);
    }
}

/// AN UNKNOWN ID IS TERMINAL for both, and the document still carries the skew discriminator.
#[test]
fn an_unknown_id_refuses_both_new_verbs_with_the_command_field() {
    let (_d, reg) = fixture();
    for verb in ["--restart", "--fork"] {
        let out = run_verb(&reg, &["--id", "ghost", verb]);
        assert_eq!(exit_code(&out), 1, "{verb}");
        assert_eq!(out.command, "session");
    }
}

/// THE SUCCESS PATH of `--restart`, which only the acceptance test covered: the pane ends, the
/// agent is launched again, and the outcome says both in the shared vocabulary.
#[test]
fn a_restart_that_worked_says_what_it_did() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> idle");
    let out = run_verb_on(&reg, &["--id", "alpha", "--restart"], pane.clone());
    assert_eq!((out.state, out.changed), ("done", true), "{out:?}");
    assert_eq!(exit_code(&out), 0);
    assert_eq!(out.verb, "restart");
    assert!(
        out.detail.contains("restarted") && out.detail.contains("started again"),
        "{}",
        out.detail
    );
    assert_eq!(pane.terminated(), vec![session], "the pane really ended");
    assert_eq!(pane.launches().len(), 1, "and the agent came back");
}

/// THE SUCCESS PATH of `--fork`, including the one thing this verb exists to report: the id of the
/// session it created.
///
/// On CODEX, deliberately: a claude source's "has this conversation ever run" probe reads
/// `$CLAUDE_CONFIG_DIR`/`$HOME`, which is the developer's own store and would make this test pass
/// or fail per machine. Codex has no such probe, and its identity comes from the pane — which is
/// what the fake answers here, with a DIFFERENT id for the child than for the source.
#[test]
fn a_fork_that_worked_names_the_child_it_created() {
    const SOURCE: &str = "11111111-2222-4333-8444-555555555555";
    const CHILD: &str = "99999999-8888-4777-8666-555555555555";

    let (_d, reg) = fixture();
    let mut registry = Registry::load(&reg).unwrap();
    registry.projects[0].engine = Some(agent_manager::registry::Engine::Codex);
    registry.projects[0].conversation_id = Some(SOURCE.into());
    registry.save(&reg).unwrap();
    let root = registry.projects[0].root.clone();
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    agent_manager::state::write_text_atomic(&paths.config(), "{\"autonomy\": \"standard\"}\n")
        .unwrap();

    let source_session = agent_manager::tmux::session_name("alpha", &root);
    let child_session = agent_manager::tmux::session_name("alpha-fork", &root);
    // A REAL IDLE CODEX FRAME, the same one the fork tests use: the idle gate reads the pane's
    // shape, and "> idle" is not one.
    const IDLE_CODEX_PANE: &str = "\u{2022} Earlier answer\n\n\u{203a} Ask Codex to do anything\n\n  gpt-5 \u{b7} 100% context left\n";
    let pane = crate::tests::FakePane::live(&source_session, IDLE_CODEX_PANE).with(|inner| {
        inner
            .codex_session_ids
            .insert(source_session.clone(), SOURCE.into());
        inner
            .codex_session_ids
            .insert(child_session.clone(), CHILD.into());
    });

    let out = run_verb_on(&reg, &["--id", "alpha", "--fork"], pane.clone());
    assert_eq!(exit_code(&out), 0, "{out:?}");
    assert_eq!(out.verb, "fork");
    assert!(
        out.detail.contains("forked") && out.detail.contains("into alpha-fork"),
        "the child's id is the point of this verb: {}",
        out.detail
    );
    // The child's row carries ITS OWN conversation, not the source's.
    let after = Registry::load(&reg).unwrap();
    let child = after
        .projects
        .iter()
        .find(|p| p.id != "alpha")
        .expect("the child row");
    assert_eq!(child.conversation_id.as_deref(), Some(CHILD));
    assert_eq!(child.forked_from.as_deref(), Some("alpha"));
    assert!(child.enabled);
    assert!(
        pane.launches().iter().any(|(s, ..)| s == &child_session),
        "the child was launched: {:?}",
        pane.launches()
    );
    assert!(
        pane.terminated().is_empty(),
        "the source was left running: {:?}",
        pane.terminated()
    );
}

/// `--audit` IS A READ VERB, and it answers 0 with the document even when the session has no
/// ledger yet: a dashboard on another machine needs "nothing to review" to be an answer rather
/// than a failure, because that is what the overlay shows for a fresh LOCAL row.
#[test]
fn the_audit_verb_reads_and_changes_nothing() {
    let (dir, reg) = fixture();
    let before = std::fs::read_to_string(&reg).unwrap();

    let out = run_verb(&reg, &["--id", "alpha", "--audit"]);
    assert_eq!((out.state, out.changed), ("done", false), "{out:?}");
    assert_eq!(exit_code(&out), 0);
    let audit = out.audit.as_ref().expect("the document carries the audit");
    assert_eq!(audit.id, "alpha");
    assert!(audit.decider_runs.is_empty() && !audit.truncated());
    assert!(
        out.detail.contains("0 decider runs"),
        "the line a human reads says what is there: {:?}",
        out.detail
    );
    assert_eq!(
        std::fs::read_to_string(&reg).unwrap(),
        before,
        "a READ verb must not touch the registry"
    );
    drop(dir);
}

/// AND IT CARRIES WHAT THE LEDGER HOLDS, bounded. Written through the ledger's own writer rather
/// than a hand-built file, so the test cannot pass against a shape the reader would reject.
///
/// IT ASSIGNS `decider_runs` DIRECTLY, past `DECIDER_RUNS_MAX` (50), so it drives a ledger
/// `job::save` cannot produce. That is deliberate — it is the only way to exercise the writer's
/// bound — but do not read it as a reachable path: every ledger cap is at or under `AUDIT_MAX`,
/// so the WRITER never cuts in practice and the reader's copy of the bound is the real control.
#[test]
fn the_audit_verb_carries_the_ledgers_runs() {
    let (dir, reg) = fixture();
    let root = dir.path().join("proj");
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    let mut ledger = agent_manager::job::AgentLoopState::fresh(Engine::Claude, Some(120), 100);
    ledger.decider_runs = (0..agent_manager::view::AUDIT_MAX as u64 + 3)
        .map(|seq| {
            crate::tests::decisions::audit_run(
                seq,
                100 + seq as i64,
                None,
                agent_manager::job::DeciderOutcome::Consulting,
            )
        })
        .collect();
    agent_manager::job::save(&paths, &ledger).unwrap();

    let out = run_verb(&reg, &["--id", "alpha", "--audit"]);
    let audit = out.audit.as_ref().expect("the document carries the audit");
    assert_eq!(audit.decider_runs.len(), agent_manager::view::AUDIT_MAX);
    assert!(audit.truncated(), "and says the oldest did not cross");
    assert_eq!(
        audit.decider_runs.first().map(|r| r.seq),
        Some(3),
        "the NEWEST end crossed"
    );
    assert!(
        out.detail.contains("older entries not shown"),
        "the human-readable line says so too: {:?}",
        out.detail
    );
}

/// TWO VERBS IS A USAGE ERROR, `--audit` included: a read beside a write would make the document's
/// `verb` a lie about what happened.
#[test]
fn the_audit_verb_cannot_be_combined_with_a_write() {
    let argv: Vec<String> = ["--id", "alpha", "--audit", "--pause"]
        .iter()
        .map(|w| w.to_string())
        .collect();
    let err = parse(&argv).expect_err("two verbs is a usage error");
    assert_eq!(err.state, "usage_error");
    assert_eq!(exit_code(&err), 2);
}

/// A JOB IS NOT A SESSION, `--audit` included. Every other verb refuses one through
/// `require_session`; this verb read the paths straight off the registry and answered 0 with a
/// document, against this surface's own exit table. Found by review.
#[test]
fn the_audit_verb_refuses_a_job_row() {
    let (dir, reg) = fixture();
    let mut registry = Registry::load(&reg).unwrap();
    registry.projects[0].launch = Some(agent_manager::registry::LaunchRecord {
        server: None,
        request_id: "550e8400-e29b-41d4-a716-446655440000".into(),
        args_hash: "hash".into(),
        state: agent_manager::registry::LaunchState::Started,
        outcome: None,
        kind: agent_manager::registry::LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    registry.save(&reg).unwrap();

    let out = run_verb(&reg, &["--id", "alpha", "--audit"]);
    assert_eq!(out.state, "failed", "{out:?}");
    assert_eq!(exit_code(&out), 1, "terminal, not ask-again");
    assert!(out.audit.is_none(), "and no document is handed back");
    assert!(
        out.detail.contains("spawn --status"),
        "the refusal names the way in: {:?}",
        out.detail
    );
    drop(dir);
}

/// AND A MISSING ID IS THE SAME FAMILY, through the same guard.
#[test]
fn the_audit_verb_refuses_an_unknown_id() {
    let (_dir, reg) = fixture();
    let out = run_verb(&reg, &["--id", "nope", "--audit"]);
    assert_eq!((out.state, exit_code(&out)), ("failed", 1), "{out:?}");
    assert!(out.audit.is_none());
}

fn create_spec(dir: &std::path::Path, tier: &str, goal: &str) -> String {
    serde_json::json!({
        "dir": dir, "name": "Release Gate", "tier": tier, "engine": "claude",
        "decider_engine": "claude", "goal": goal, "cadence_s": 600
    })
    .to_string()
}

#[test]
fn create_parses_with_no_id_and_refuses_one() {
    let args = parsed(&[
        "--create",
        &create_spec(std::path::Path::new("/p"), "standard", ""),
    ]);
    assert!(matches!(args.verb, Verb::Create(_)));
    assert_eq!(args.id, "");
    let with_id = rejected(&[
        "--id",
        "a",
        "--create",
        &create_spec(std::path::Path::new("/p"), "standard", ""),
    ]);
    assert!(with_id.detail.contains("takes no --id"), "{with_id:?}");
    let bad = rejected(&["--create", "{\"dir\":1}"]);
    assert_eq!(
        bad.command, "session",
        "a bad spec keeps the skew discriminator"
    );
    assert!(bad.detail.contains("not a session spec"), "{bad:?}");
}

/// THE NEW ID IS THE DOCUMENT'S `id`, because the dashboard that asked has no other way to learn
/// which row it made. An Autopilot create starts nothing here: its launch is pmd's.
#[test]
fn an_autopilot_create_registers_the_row_and_names_it_in_the_document() {
    let (dir, reg) = fixture();
    let target = std::fs::canonicalize(dir.path().join("proj")).unwrap();
    let out = run_verb(
        &reg,
        &["--create", &create_spec(&target, "autopilot", "ship it")],
    );
    assert_eq!(exit_code(&out), 0, "{out:?}");
    assert_eq!(out.verb, "create");
    let rows = Registry::load(&reg).unwrap().projects;
    let made = rows
        .iter()
        .find(|p| p.id == out.id)
        .expect("the document names the new row");
    assert_ne!(made.id, "alpha");
    assert_eq!(made.display_name.as_deref(), Some("Release Gate"));
    assert!(
        out.detail.contains("no pmd is running on this host"),
        "with no pmd the caller must be told nothing drives it: {out:?}"
    );
}

/// A Standard create starts its agent HERE, carrying the Message as its first turn.
#[test]
fn a_standard_create_starts_its_agent_with_the_message() {
    let (dir, reg) = fixture();
    let target = std::fs::canonicalize(dir.path().join("proj")).unwrap();
    let pane = crate::tests::FakePane::default();
    let out = run_verb_on(
        &reg,
        &["--create", &create_spec(&target, "standard", "hello there")],
        pane.clone(),
    );
    assert_eq!(exit_code(&out), 0, "{out:?}");
    let launched = pane.launched_env();
    assert_eq!(launched.len(), 1, "exactly one agent started: {out:?}");
    assert_eq!(launched[0].1.session_id, out.id);
    assert_eq!(launched[0].1.registry.as_deref(), Some(reg.as_path()));
}

/// OVER SSH THERE IS NOBODY TO ASK before making a folder, so a missing one is refused, named,
/// and nothing is written.
#[test]
fn a_create_in_a_missing_directory_is_refused_and_writes_nothing() {
    let (dir, reg) = fixture();
    let before = std::fs::read_to_string(&reg).unwrap();
    let missing = dir.path().join("nope");
    let out = run_verb(&reg, &["--create", &create_spec(&missing, "standard", "")]);
    assert_eq!(exit_code(&out), 1, "{out:?}");
    assert!(
        out.detail.contains("nope") && out.detail.contains("create it there first"),
        "{out:?}"
    );
    assert_eq!(std::fs::read_to_string(&reg).unwrap(), before);
}

#[test]
fn an_autopilot_create_with_no_goal_is_refused() {
    let (dir, reg) = fixture();
    let target = std::fs::canonicalize(dir.path().join("proj")).unwrap();
    let out = run_verb(&reg, &["--create", &create_spec(&target, "autopilot", "")]);
    assert_eq!(exit_code(&out), 1, "{out:?}");
    assert!(out.detail.contains("needs a goal"), "{out:?}");
}

/// A STANDARD CREATE WHOSE AGENT DID NOT START says `r`, never Enter: on an enabled far row Enter
/// attaches, and only a paused one may be told to press it.
#[test]
fn a_create_whose_agent_did_not_start_points_at_r_not_enter() {
    let (dir, reg) = fixture();
    let target = std::fs::canonicalize(dir.path().join("proj")).unwrap();
    let pane = crate::tests::FakePane::default();
    pane.arm_launch_error(
        &agent_manager::tmux::session_name("proj", &target),
        agent_manager::tmux::LaunchError::NotOnPath("claude".into()),
    );
    let out = run_verb_on(
        &reg,
        &["--create", &create_spec(&target, "standard", "")],
        pane,
    );
    assert_eq!(exit_code(&out), 0, "the row was made: {out:?}");
    assert!(
        out.detail.contains("did not start") && out.detail.contains("r restarts it"),
        "{out:?}"
    );
    assert!(!out.detail.contains("Enter"), "{out:?}");
}

/// A READ OF THIS HOST'S DISK for a far dashboard's create form. No row, so no `--id`.
#[test]
fn complete_dir_answers_this_hosts_directories_and_takes_no_id() {
    let (d, reg) = fixture();
    std::fs::create_dir_all(d.path().join("far/projects")).unwrap();
    let text = format!("{}/far/pro", d.path().display());
    let out = run_verb(&reg, &["--complete-dir", &text]);
    assert_eq!(exit_code(&out), 0, "{}", out.detail);
    assert_eq!(out.detail, "1 directory");
    let c = out.completion.expect("the verb's answer");
    assert_eq!(c.options, vec!["projects".to_string()]);
    assert_eq!(c.tail.as_deref(), Some("jects/"));
    std::fs::create_dir_all(d.path().join("far/prose")).unwrap();
    assert_eq!(
        run_verb(&reg, &["--complete-dir", &text]).detail,
        "2 directories"
    );
    let refused = rejected(&["--complete-dir", "/x", "--id", "alpha"]);
    assert_eq!(exit_code(&refused), 2);
    assert!(
        refused.detail.contains("takes no --id"),
        "{}",
        refused.detail
    );
}

#[test]
fn complete_dir_needs_a_path() {
    let refused = rejected(&["--complete-dir"]);
    assert!(
        refused.detail.contains("needs a directory path"),
        "{}",
        refused.detail
    );
}

/// `--steering` READS the goal and directive and changes nothing; `--directive` writes the same
/// file `i` does, idempotently; `--rescind-directive` removes it, idempotently.
#[test]
fn steering_reads_and_the_directive_verbs_write_the_same_file_as_i() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");

    let empty = run_verb(&reg, &["--id", "alpha", "--steering"]);
    assert_eq!((empty.state, empty.changed), ("done", false));
    assert_eq!(empty.steering.as_deref(), Some(&Default::default()));

    run_verb(&reg, &["--id", "alpha", "--goal", "ship the importer"]);
    let set = run_verb(
        &reg,
        &["--id", "alpha", "--directive", "never push to main"],
    );
    assert_eq!((set.state, set.changed), ("done", true));
    assert_eq!(
        std::fs::read_to_string(paths.directive()).unwrap(),
        "never push to main"
    );
    let again = run_verb(
        &reg,
        &["--id", "alpha", "--directive", "never push to main"],
    );
    assert_eq!((again.state, again.changed), ("done", false));

    let read = run_verb(&reg, &["--id", "alpha", "--steering"]);
    let steering = read.steering.expect("the verb's document");
    assert_eq!(steering.goal.trim(), "ship the importer");
    assert_eq!(steering.directive, "never push to main");
    assert!(
        render(&run_verb(&reg, &["--id", "alpha", "--steering"]), true).contains("\"steering\""),
        "the JSON carries the field"
    );
    assert!(
        !render(&run_verb(&reg, &["--id", "alpha", "--pause"]), true).contains("steering"),
        "and no other verb's document does"
    );

    let gone = run_verb(&reg, &["--id", "alpha", "--rescind-directive"]);
    assert_eq!((gone.state, gone.changed), ("done", true));
    assert!(!paths.directive().exists());
    let still = run_verb(&reg, &["--id", "alpha", "--rescind-directive"]);
    assert_eq!((still.state, still.changed), ("done", false));
}

/// An EMPTY `--directive` is a usage error, for `--goal`'s reason, and the error names the verb
/// that does clear one. A missing row refuses every new verb.
#[test]
fn an_empty_directive_is_refused_and_a_missing_row_refuses_the_new_verbs() {
    let err = parse(&[
        "--id".into(),
        "alpha".into(),
        "--directive".into(),
        "  ".into(),
    ])
    .expect_err("a usage error");
    assert_eq!(exit_code(&err), 2);
    assert!(err.detail.contains("--rescind-directive"), "{}", err.detail);

    let (_d, reg) = fixture();
    for verb in [
        vec!["--steering"],
        vec!["--directive", "x"],
        vec!["--rescind-directive"],
    ] {
        let mut words = vec!["--id", "nobody"];
        words.extend(verb.iter().copied());
        let out = run_verb(&reg, &words);
        assert_eq!(exit_code(&out), 1, "{words:?}: {}", out.detail);
        assert!(out.detail.contains("gone from the list"), "{}", out.detail);
    }
}

/// No test starts a real pmd; a verb that asks gets this answer.
fn no_pmd_start(_registry: &std::path::Path, _socket: &str) -> crate::daemonctl::DaemonEnsure {
    crate::daemonctl::DaemonEnsure::Failed("tests start no pmd".into())
}

/// One verb with a COUNTING start, answering `answer` — how `--start-pmd` is observed without a
/// daemon.
fn run_counting_starts(
    reg: &std::path::Path,
    words: &[&str],
    answer: crate::daemonctl::DaemonEnsure,
) -> (Output, usize) {
    let mut argv: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    argv.push("--registry".into());
    argv.push(reg.display().to_string());
    let args = parse(&argv).unwrap().unwrap();
    let calls = std::cell::Cell::new(0usize);
    let start = |_r: &std::path::Path, _s: &str| {
        calls.set(calls.get() + 1);
        match &answer {
            crate::daemonctl::DaemonEnsure::Started => crate::daemonctl::DaemonEnsure::Started,
            crate::daemonctl::DaemonEnsure::AlreadyRunning => {
                crate::daemonctl::DaemonEnsure::AlreadyRunning
            }
            crate::daemonctl::DaemonEnsure::Failed(why) => {
                crate::daemonctl::DaemonEnsure::Failed(why.clone())
            }
        }
    };
    let d = super::SessionDeps {
        env: &|_| None,
        default_registry: &|| std::path::PathBuf::from("/nonexistent/registry.json"),
        driver: &dead_driver,
        start_pmd: &start,
    };
    let out = super::run(&args, &d);
    (out, calls.get())
}

/// `--start-pmd` QUALIFIES ONLY THE THREE VERBS WHOSE OUTCOME WAITS ON A PMD. On any other verb it
/// is a usage error, never silently ignored.
#[test]
fn start_pmd_parses_only_beside_the_verbs_that_wait_on_a_pmd() {
    assert!(parsed(&["--id", "a", "--tier", "autopilot", "--start-pmd"]).start_pmd);
    assert!(parsed(&["--id", "a", "--start-pmd", "--restart"]).start_pmd);
    assert!(
        parsed(&[
            "--create",
            &create_spec(std::path::Path::new("/p"), "autopilot", "g"),
            "--start-pmd",
        ])
        .start_pmd
    );
    assert!(!parsed(&["--id", "a", "--restart"]).start_pmd);
    for words in [
        vec!["--id", "a", "--pause", "--start-pmd"],
        vec!["--id", "a", "--tier", "standard", "--start-pmd"],
        vec!["--id", "a", "--steering", "--start-pmd"],
    ] {
        let err = rejected(&words);
        assert_eq!(exit_code(&err), 2, "{words:?}");
        assert!(
            err.detail.contains("--start-pmd only qualifies"),
            "{}",
            err.detail
        );
    }
}

/// `--tier autopilot --start-pmd` writes the dial, THEN starts this host's pmd, and says so.
/// Without the flag the CLI starts nothing, as before.
#[test]
fn autopilot_with_start_pmd_starts_this_hosts_pmd_after_the_dial() {
    let (_d, reg) = fixture();
    run_verb(&reg, &["--id", "alpha", "--goal", "ship it"]);
    let (out, starts) = run_counting_starts(
        &reg,
        &["--id", "alpha", "--tier", "autopilot", "--start-pmd"],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(exit_code(&out), 0, "{out:?}");
    assert_eq!(starts, 1);
    assert!(out.detail.contains("pmd started"), "{}", out.detail);

    let (_d2, reg2) = fixture();
    run_verb(&reg2, &["--id", "alpha", "--goal", "ship it"]);
    let (plain, none) = run_counting_starts(
        &reg2,
        &["--id", "alpha", "--tier", "autopilot"],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(exit_code(&plain), 0);
    assert_eq!(none, 0, "no flag, no start");

    // A REFUSED DIAL STARTS NOTHING: with no goal the far side refuses autopilot first.
    let (_d3, reg3) = fixture();
    let (refused, zero) = run_counting_starts(
        &reg3,
        &["--id", "alpha", "--tier", "autopilot", "--start-pmd"],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(exit_code(&refused), 1, "{refused:?}");
    assert_eq!(zero, 0);
}

/// A START THAT FAILS IS NAMED BESIDE THE OUTCOME; the dial was still written.
#[test]
fn a_failed_pmd_start_is_reported_beside_the_outcome() {
    let (_d, reg) = fixture();
    run_verb(&reg, &["--id", "alpha", "--goal", "ship it"]);
    let (out, starts) = run_counting_starts(
        &reg,
        &["--id", "alpha", "--tier", "autopilot", "--start-pmd"],
        crate::daemonctl::DaemonEnsure::Failed("pmd binary not found at /x/pmd".into()),
    );
    assert_eq!((exit_code(&out), starts), (0, 1));
    assert!(
        out.detail
            .contains("but pmd could not be started (pmd binary not found"),
        "{}",
        out.detail
    );
}

/// `--restart --start-pmd` STARTS NOTHING FOR A ROW PMD DOES NOT DRIVE: a Standard restart is
/// launched here.
#[test]
fn restart_with_start_pmd_starts_nothing_for_an_undriven_row() {
    let (_d, reg) = fixture();
    let (_out, starts) = run_counting_starts(
        &reg,
        &["--id", "alpha", "--restart", "--start-pmd"],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(starts, 0);
}

/// `--create --start-pmd` starts pmd for an AUTOPILOT row, which nothing drives until one runs, and
/// the outcome no longer says none runs.
#[test]
fn an_autopilot_create_with_start_pmd_starts_this_hosts_pmd() {
    let (dir, reg) = fixture();
    let target = std::fs::canonicalize(dir.path().join("proj")).unwrap();
    let (out, starts) = run_counting_starts(
        &reg,
        &[
            "--create",
            &create_spec(&target, "autopilot", "ship it"),
            "--start-pmd",
        ],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(exit_code(&out), 0, "{out:?}");
    assert_eq!(starts, 1);
    assert!(out.detail.contains("pmd started"), "{}", out.detail);
    assert!(
        !out.detail.contains("no pmd is running on this host"),
        "{}",
        out.detail
    );
}

/// A STANDARD create with `--start-pmd` starts none (it launches its own agent), and a REFUSED
/// create starts none: the start runs only once the row exists. Found by review.
#[test]
fn a_standard_or_refused_create_starts_no_pmd() {
    let (dir, reg) = fixture();
    let target = std::fs::canonicalize(dir.path().join("proj")).unwrap();
    let (_out, standard) = run_counting_starts(
        &reg,
        &[
            "--create",
            &create_spec(&target, "standard", ""),
            "--start-pmd",
        ],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(standard, 0);
    let missing = dir.path().join("no-such-dir");
    let (refused, none) = run_counting_starts(
        &reg,
        &[
            "--create",
            &create_spec(&missing, "autopilot", "g"),
            "--start-pmd",
        ],
        crate::daemonctl::DaemonEnsure::Started,
    );
    assert_eq!(exit_code(&refused), 1, "{refused:?}");
    assert_eq!(none, 0);
}

/// A DRIVEN `--restart --start-pmd` DOES start pmd, and a failed start is named on the refusal
/// rather than hidden behind "no pmd is running".
#[test]
fn a_driven_restart_with_start_pmd_starts_it_and_names_a_failed_start() {
    let (_d, reg) = fixture();
    run_verb(&reg, &["--id", "alpha", "--goal", "ship it"]);
    run_verb(&reg, &["--id", "alpha", "--tier", "autopilot"]);
    let (out, starts) = run_counting_starts(
        &reg,
        &["--id", "alpha", "--restart", "--start-pmd"],
        crate::daemonctl::DaemonEnsure::Failed("pmd binary not found at /x/pmd".into()),
    );
    assert_eq!(starts, 1);
    assert_eq!(exit_code(&out), 1, "{out:?}");
    assert!(
        out.detail
            .contains("pmd could not be started: pmd binary not found"),
        "{}",
        out.detail
    );
}

/// `--jobs` LISTS THE JOB ROWS that every other verb refuses, and nothing else; it names no
/// session, and its document still carries the skew discriminator.
#[test]
fn jobs_lists_only_the_job_rows() {
    let (_d, reg) = fixture();
    let mut registry = Registry::load(&reg).unwrap();
    let mut kid = registry.projects[0].clone();
    kid.id = "kid-1".into();
    kid.spawned_by = Some("alpha".into());
    kid.launch = Some(agent_manager::registry::LaunchRecord {
        server: None,
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: agent_manager::registry::LaunchState::Started,
        outcome: None,
        kind: agent_manager::registry::LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    registry.projects.push(kid);
    registry.save(&reg).unwrap();

    let out = run_verb(&reg, &["--jobs"]);
    assert_eq!(exit_code(&out), 0, "{out:?}");
    assert_eq!((out.command, out.verb), ("session", "jobs"));
    let jobs = out.jobs.as_ref().expect("the verb's document");
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].id, "kid-1");
    assert!(jobs[0].job);
    assert_eq!(jobs[0].spawned_by.as_deref(), Some("alpha"));
    assert_eq!(out.detail, "1 job");
    // What the far reader parses: the rendered document, not the struct.
    let rendered = render(&out, true);
    assert_eq!(
        agent_manager::remote::fleet::parse_jobs(&rendered).map(|j| j.len()),
        Some(1)
    );
    // And this build's own usage error is the "older host" answer the reader treats as no jobs.
    let usage = render(&rejected(&["--jobs", "--id", "x"]), true);
    assert_eq!(
        agent_manager::remote::fleet::parse_jobs(&usage).map(|j| j.len()),
        Some(0)
    );
}

/// No job rows is an answer too, worded as one.
#[test]
fn jobs_with_none_says_so() {
    let (_d, reg) = fixture();
    let out = run_verb(&reg, &["--jobs"]);
    assert_eq!(exit_code(&out), 0);
    assert_eq!(out.jobs.as_deref().map(<[_]>::len), Some(0));
    assert_eq!(out.detail, "0 jobs");
}

/// `--jobs` names no session, and a registry that cannot be read refuses as every verb does.
#[test]
fn jobs_takes_no_id_and_needs_a_registry() {
    let err = rejected(&["--jobs", "--id", "alpha"]);
    assert!(err.detail.contains("takes no --id"), "{}", err.detail);
    let d = tempfile::tempdir().unwrap();
    let garbage = d.path().join("registry.json");
    std::fs::write(&garbage, "not json").unwrap();
    let out = run_verb(&garbage, &["--jobs"]);
    assert_eq!(exit_code(&out), 1, "{out:?}");
    assert_eq!(out.jobs, None);
}

/// THE CALL THE POLL MAKES PARSES HERE. Both an older build and a malformed call answer
/// `usage_error`, which the reader takes as "no jobs" — so a bug in how the dashboard builds the
/// call would read as every host having none. Pinned by parsing the poll's own argv.
#[test]
fn the_polls_jobs_call_is_a_valid_invocation() {
    let argv = agent_manager::remote::RemoteHost::new("h").jobs_argv();
    let line = argv.last().expect("the remote line");
    let words: Vec<String> = line
        .split(' ')
        .map(|w| w.trim_matches('\'').to_string())
        .collect();
    assert_eq!(words[1], "session", "{line}");
    let args = parse(&words[2..]).expect("parses").expect("not help");
    assert_eq!(args.verb, super::Verb::Jobs);
    assert!(args.json);
}

// ---- `--job-log`: the one verb that wants a JOB row ---------------------------------------

/// Turn `fixture`'s `alpha` into a JOB row, which is what `--job-log` needs and every other verb
/// refuses. The same `LaunchRecord` the `--audit` and `--jobs` tests build.
fn make_alpha_a_job(reg: &std::path::Path) {
    let mut registry = Registry::load(reg).unwrap();
    registry.projects[0].launch = Some(agent_manager::registry::LaunchRecord {
        server: None,
        request_id: "r1".into(),
        args_hash: "h".into(),
        state: agent_manager::registry::LaunchState::Started,
        outcome: None,
        kind: agent_manager::registry::LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    registry.save(reg).unwrap();
}

/// Write `alpha`'s `job.log` with one stream-json event per line of `texts`.
fn write_job_log(dir: &std::path::Path, texts: &[&str]) {
    let paths = agent_manager::state::ProjectPaths::for_session(dir.join("proj"), "alpha");
    std::fs::create_dir_all(paths.steps_dir()).unwrap();
    let raw: String = texts
        .iter()
        .map(|t| {
            serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": t}]}})
                .to_string()
                + "\n"
        })
        .collect();
    std::fs::write(paths.job_log(), raw).unwrap();
}

/// THE VERB'S POINT: a far job's RENDERED transcript tail, so a dashboard on another machine can
/// show what a finished job produced — its pane is gone by then, so a capture answers nothing.
/// The far side renders, so the answer is prose and the reader parses no stream-json.
#[test]
fn the_job_log_verb_renders_a_jobs_transcript_tail() {
    let (dir, reg) = fixture();
    make_alpha_a_job(&reg);
    write_job_log(dir.path(), &["first", "second", "third"]);
    let before = std::fs::read_to_string(&reg).unwrap();

    let out = run_verb(&reg, &["--id", "alpha", "--job-log"]);
    assert_eq!((out.state, exit_code(&out)), ("done", 0), "{out:?}");
    assert_eq!((out.command, out.verb), ("session", "job_log"));
    assert_eq!(
        out.job_log.as_deref(),
        Some("first\nsecond\nthird"),
        "rendered, never the raw stream-json"
    );
    assert!(out.detail.contains("3 transcript lines"), "{}", out.detail);
    assert_eq!(
        std::fs::read_to_string(&reg).unwrap(),
        before,
        "a READ verb must not touch the registry"
    );

    // AND `--lines` IS THE DEPTH, counted from the newest end like every other tail here.
    let deep = run_verb(&reg, &["--id", "alpha", "--job-log", "--lines", "1"]);
    assert_eq!(deep.job_log.as_deref(), Some("third"));
    assert!(
        deep.detail.ends_with("1 transcript line"),
        "and counts it in the singular: {:?}",
        deep.detail
    );
}

/// A JOB THAT HAS REPORTED NOTHING YET IS AN ORDINARY STATE, not a failure: exit 0 and an EMPTY
/// string, which the caller draws its own placeholder for. An ABSENT field means an older far
/// build instead, so the two must not be confused.
#[test]
fn the_job_log_verb_answers_empty_for_a_job_with_no_log() {
    let (_dir, reg) = fixture();
    make_alpha_a_job(&reg);

    let out = run_verb(&reg, &["--id", "alpha", "--job-log"]);
    assert_eq!((out.state, exit_code(&out)), ("done", 0), "{out:?}");
    assert_eq!(out.command, "session");
    assert_eq!(out.job_log.as_deref(), Some(""));
    assert!(
        out.detail.contains("nothing reported yet"),
        "{}",
        out.detail
    );
    // The field is PRESENT in the rendered document, which is what a far reader parses.
    let doc: serde_json::Value = serde_json::from_str(&render(&out, true)).unwrap();
    assert_eq!(doc["job_log"], "");
}

/// A LOG THAT IS THERE AND CANNOT BE READ IS TERMINAL, because retrying reads the same bytes —
/// unlike the absent log above, which is an answer.
#[test]
fn the_job_log_verb_fails_when_the_log_cannot_be_read() {
    let (dir, reg) = fixture();
    make_alpha_a_job(&reg);
    let paths = agent_manager::state::ProjectPaths::for_session(dir.path().join("proj"), "alpha");
    // A DIRECTORY where the log goes: the one read failure a test can arrange without root.
    std::fs::create_dir_all(paths.job_log()).unwrap();

    let out = run_verb(&reg, &["--id", "alpha", "--job-log"]);
    assert_eq!((out.state, exit_code(&out)), ("failed", 1), "{out:?}");
    assert_eq!(out.command, "session");
    assert_eq!(out.job_log, None);
    assert!(out.detail.contains("could not read"), "{}", out.detail);
}

/// THE INVERSION, PINNED: every other verb refuses a JOB row, and this one refuses a SESSION row.
/// `fixture`'s `alpha` is a plain session, so it is the case a reader of the table above expects to
/// work — and it must not.
#[test]
fn the_job_log_verb_refuses_a_session_row() {
    let (_dir, reg) = fixture();
    let out = run_verb(&reg, &["--id", "alpha", "--job-log"]);
    assert_eq!((out.state, exit_code(&out)), ("failed", 1), "{out:?}");
    assert_eq!(out.command, "session");
    assert_eq!(out.job_log, None, "and no transcript is handed back");
    assert!(
        out.detail.contains("not a child job"),
        "the refusal names that it is not a job: {:?}",
        out.detail
    );
}

/// AND AN UNKNOWN ID IS THE SAME FAMILY, as it is for `--audit`.
#[test]
fn the_job_log_verb_refuses_an_unknown_id() {
    let (_dir, reg) = fixture();
    let out = run_verb(&reg, &["--id", "nope", "--job-log"]);
    assert_eq!((out.state, exit_code(&out)), ("failed", 1), "{out:?}");
    assert_eq!(out.command, "session");
    assert_eq!(out.job_log, None);
}

/// TWO VERBS IS A USAGE ERROR, `--job-log` included, and the document still carries the skew
/// discriminator — an older far build answers exit 2 for the unknown flag and must not be told
/// apart from this by wording.
#[test]
fn the_job_log_verb_cannot_be_combined_with_another_verb() {
    // BOTH ORDERS. Only one of them proves THIS verb goes through the shared guard: written the
    // other way round, the refusal comes from the second verb's own `set` and a `--job-log` that
    // assigned the slot directly would still pass.
    for argv in [
        ["--id", "alpha", "--job-log", "--audit"],
        ["--id", "alpha", "--audit", "--job-log"],
    ] {
        let err = rejected(&argv);
        assert_eq!((err.state, exit_code(&err)), ("usage_error", 2), "{err:?}");
        let doc: serde_json::Value = serde_json::from_str(&render(&err, true)).unwrap();
        assert_eq!(doc["command"], "session");
    }
    // AND IT NAMES A SESSION, so the missing-id guard is the shared one.
    assert_eq!(exit_code(&rejected(&["--job-log"])), 2);
}

/// `--lines` DEFAULTS AND CLAMPS rather than refusing a big number, qualifies this verb alone, and
/// is still a usage error when it is not a number at all.
#[test]
fn the_job_logs_depth_defaults_and_clamps() {
    assert_eq!(
        parsed(&["--id", "a", "--job-log"]).lines,
        super::JOB_LOG_LINES
    );
    assert_eq!(
        parsed(&["--id", "a", "--job-log", "--lines", "12"]).lines,
        12
    );
    assert_eq!(
        parsed(&["--lines", "99999999", "--id", "a", "--job-log"]).lines,
        super::JOB_LOG_LINES_MAX,
        "given on either side of its verb, and clamped"
    );
    let stray = rejected(&["--id", "a", "--audit", "--lines", "10"]);
    assert!(
        stray.detail.contains("only qualifies --job-log"),
        "{}",
        stray.detail
    );
    let nan = rejected(&["--id", "a", "--job-log", "--lines", "lots"]);
    assert_eq!((nan.command, exit_code(&nan)), ("session", 2), "{nan:?}");
}

/// `--forget` DROPS THE ROW AND KILLS NOTHING, and says what it left behind.
///
/// The pane is ABSENT here, which is the case the verb is for. A live one is refused by
/// `forget_refuses_while_the_terminal_is_running_because_the_next_pmd_would_end_it`.
/// → `docs/decisions.md`, "a row is forgotten without a claim about its child".
#[test]
fn forget_drops_the_row_and_names_what_it_kept() {
    let (_d, reg) = fixture();
    let pane = crate::tests::FakePane::default();

    let out = run_verb_on(&reg, &["--id", "alpha", "--forget", "--yes"], pane.clone());

    assert_eq!((out.state, out.changed), ("done", true));
    assert_eq!(exit_code(&out), 0);
    assert!(
        pane.terminated().is_empty(),
        "no terminal was ended: {:?}",
        pane.terminated()
    );
    assert!(Registry::load(&reg).unwrap().projects.is_empty());
    assert!(
        out.detail.contains("nothing was killed") && out.detail.contains("is kept"),
        "a caller told only \"forgotten\" would think the files were gone: {}",
        out.detail
    );
}

/// A FORGET IS NOT A DELAYED KILL, which is what it was until this gate.
///
/// `daemon::reap::sweep_orphan_loops` ends every `pm-*` session with no row, so dropping the row of
/// a LIVE terminal hands it to the next pmd start — and an install restarts pmd. Measured on macOS
/// with real panes by the `pmtui` session: a forgotten job row and a forgotten chat row both kept
/// running, then pmd logged "startup swept 2 orphan project terminal(s)" and both were gone, while
/// the control rows without a forget survived the same start.
/// → `docs/decisions.md`, "a row is forgotten without a claim about its child".
#[test]
fn forget_refuses_while_the_terminal_is_running_because_the_next_pmd_would_end_it() {
    let (_d, reg) = fixture();
    let root = Registry::load(&reg).unwrap().projects[0].root.clone();
    let session = agent_manager::tmux::session_name("alpha", &root);
    let pane = crate::tests::FakePane::live(&session, "> idle");

    let out = run_verb_on(&reg, &["--id", "alpha", "--forget", "--yes"], pane.clone());

    assert_eq!(exit_code(&out), 1, "{}", out.detail);
    assert!(
        out.detail.contains("--remove"),
        "it must name the verb that DOES close a reachable session: {}",
        out.detail
    );
    assert!(
        pane.terminated().is_empty(),
        "and it ended nothing on the way out: {:?}",
        pane.terminated()
    );
    assert_eq!(
        Registry::load(&reg).unwrap().projects.len(),
        1,
        "the row is still there"
    );
}

/// FORGET DROPS A ROW FOR GOOD, so over ssh it is confirmed in the arguments or it does not run —
/// `--remove`'s rule, for the same reason. The refusal says what forget does NOT do, because that
/// is the half a caller reaching for it after a refused removal needs to weigh.
#[test]
fn forget_without_yes_is_a_usage_error() {
    let doc = rejected(&["--id", "alpha", "--forget"]);
    assert_eq!(exit_code(&doc), 2);
    assert_eq!(doc.command, "session");
    assert!(doc.detail.contains("--yes"), "{}", doc.detail);
    assert!(
        doc.detail.contains("tells its parent nothing"),
        "{}",
        doc.detail
    );
}

/// `--expect-instance` qualifies `--forget` as it qualifies `--remove`: forgetting the wrong
/// instance is exactly the harm that guard exists for.
#[test]
fn expect_instance_qualifies_forget_too() {
    assert_eq!(
        parsed(&[
            "--id",
            "alpha",
            "--forget",
            "--yes",
            "--expect-instance",
            "r1",
        ])
        .expect_instance
        .as_deref(),
        Some("r1")
    );
    let doc = rejected(&["--id", "alpha", "--pause", "--expect-instance", "r1"]);
    assert_eq!(exit_code(&doc), 2);
    assert!(doc.detail.contains("--forget"), "{}", doc.detail);
}
