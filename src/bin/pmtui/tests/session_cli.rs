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
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--tier", "autopilot"]).state,
        "done"
    );
    assert_eq!(
        run_verb(&reg, &["--id", "alpha", "--cadence", "20m"]).state,
        "done"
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
    };
    assert_eq!(super::run(&args, &d).state, "done", "absolute env was used");

    let reg3 = reg.clone();
    let d = super::SessionDeps {
        env: &|_| Some("relative/registry.json".to_string()),
        default_registry: &move || reg3.clone(),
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
