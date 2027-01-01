use super::*;

#[test]
fn codex_consult_argv_is_read_only_bounded_and_prepends_the_system_prompt() {
    let argv = build_supervisor_command_codex(
        Some("openai.gpt-5.5"),
        "SYS-PROMPT-MARKER",
        "USER-PROMPT-MARKER",
        "/tmp/advice-7.last",
        180,
        5,
    );
    let joined = argv.join(" ");
    // Shell-timeout bound, same outer bound as the claude path.
    assert!(argv.windows(3).any(|w| w == ["-k", "5", "180"]));
    // codex, non-interactive, READ-ONLY (mirrors claude's --permission-mode plan: reads yes,
    // writes never — the worker owns the tree), outside-a-git-repo tolerant.
    assert!(argv.contains(&"codex".to_string()));
    assert!(argv.contains(&"exec".to_string()));
    assert!(argv.windows(2).any(|w| w == ["-s", "read-only"]));
    assert!(argv.contains(&"--skip-git-repo-check".to_string()));
    // The verdict is isolated into the last-message file (robust vs. scraping chatter).
    assert!(
        argv.windows(2)
            .any(|w| w == ["--output-last-message", "/tmp/advice-7.last"])
    );
    // Model pin passed when Some.
    assert!(argv.windows(2).any(|w| w == ["-m", "openai.gpt-5.5"]));
    // codex has NO --json-schema / --bare / --system-prompt: the system prompt rides IN the
    // prompt, after `--`.
    assert!(!joined.contains("--json-schema"));
    assert!(!joined.contains("--system-prompt"));
    assert!(!argv.contains(&"--bare".to_string()));
    let dashdash = argv
        .iter()
        .position(|a| a == "--")
        .expect("prompt is the trailing positional");
    let tail = argv[dashdash + 1..].join(" ");
    assert!(tail.contains("SYS-PROMPT-MARKER") && tail.contains("USER-PROMPT-MARKER"));
    // NOT the claude env prefix — that is claude-hook-specific (the codex worker arm omits it too).
    assert_ne!(&argv[0], "env");
}

#[test]
fn codex_consult_omits_model_flag_when_unset() {
    let argv = build_supervisor_command_codex(None, "s", "p", "/tmp/x.last", 180, 5);
    assert!(
        !argv.contains(&"-m".to_string()),
        "no -m when the model pin is unset (codex uses its default)"
    );
}

/// BOTH ENGINES START WITH AND WITHOUT `timeout`, run for real against a PATH that holds only stubs.
/// macOS ships no `timeout`, and a consult that named it as the program never ran there.
#[test]
fn a_consult_runs_whether_or_not_the_machine_has_timeout() {
    use std::os::unix::fs::PermissionsExt;
    let stub = |dir: &std::path::Path, name: &str| {
        let path = dir.join(name);
        std::fs::write(
            &path,
            format!("#!/bin/sh\necho {name} \"$1\" \"$2\" \"$3\"\n"),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let claude = build_supervisor_command("m", "s", "{}", "p", 180, 5, None);
    let codex = build_supervisor_command_codex(None, "s", "p", "/tmp/x.last", 180, 5);
    for (argv, engine, first) in [
        (&claude[3..], "claude", "claude --bare -p --model"),
        (&codex[..], "codex", "codex exec -s read-only"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let run = || {
            let out = std::process::Command::new(&argv[0])
                .args(&argv[1..])
                .env("PATH", dir.path())
                .output()
                .unwrap();
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        stub(dir.path(), engine);
        assert_eq!(run(), first, "{engine} without timeout");
        stub(dir.path(), "timeout");
        assert_eq!(run(), "timeout -k 5 180", "{engine} with timeout");
    }
}
