//! Launching the agent that does the work: the two knobs every launch shares
//! ([`PermissionMode`], [`Resume`]) and the exact argv for the two shapes a worker takes —
//! the ephemeral headless `-p` worker and the persistent interactive REPL the daemon
//! nudges. One module because the two shapes must not drift: they share the `env` prefix,
//! the unattended permission posture, and the session-anchoring rules.

use std::path::{Path, PathBuf};

use crate::registry::Engine;
use crate::tmux::{ENV_BIN, ENV_SESSION, ENV_STATE_DIR};

/// Permission posture for a worker. Read-only phases run in `Plan`; code phases in `AcceptEdits`;
/// agent-loop and job workers in `Auto`.
///
/// `acceptEdits` auto-approves file edits ONLY, so every non-edit tool call is `permission_denied`
/// with no prompt to grant it — a headless worker could never use its own tools. `--permission-mode
/// auto` lets Claude's classifier decide per action, which is what an unattended agent needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionMode {
    Plan,
    AcceptEdits,
    Auto,
}

impl PermissionMode {
    /// The value passed to `claude --permission-mode`.
    pub(super) fn claude_arg(self) -> &'static str {
        match self {
            PermissionMode::Plan => "plan",
            PermissionMode::AcceptEdits => "acceptEdits",
            PermissionMode::Auto => "auto",
        }
    }
}

/// How a worker's conversation is anchored across wakes.
///
/// Phase workers are stateless: `Fresh { session_id: None }` adds
/// `--no-session-persistence` so nothing is kept between steps. Agent-loop / job
/// workers instead persist and resume ONE conversation by id, so the agent keeps
/// its working memory across heartbeat wakes:
/// - `Fresh { session_id: Some(id) }` pins a caller-chosen claude session id and
///   persists it (no `--no-session-persistence`). Codex has no caller-chosen id,
///   so it ignores `session_id` and mints its own (captured from `--json` later).
/// - `Continue(id)` resumes that specific conversation: claude `--resume <id>`,
///   codex `exec resume <id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resume {
    Fresh { session_id: Option<String> },
    Continue(String),
}

/// Whether persistent interactive launches should install the turn-completion hook.
/// Shared by pmd and pmtui so a Standard terminal can become Autopilot without
/// changing its instrumentation.
pub fn turn_hook_enabled() -> bool {
    turn_hook_value_enabled(std::env::var("PM_TURN_HOOK").ok().as_deref())
}

pub(super) fn turn_hook_value_enabled(value: Option<&str>) -> bool {
    !matches!(value.map(str::trim), Some("off" | "0" | "false"))
}

/// Build the argv to launch a phase worker for `engine`. The worker is told (in `prompt`) to write
/// its machine result to the result path; this only constructs the invocation. `add_dirs` grants
/// extra tool/write dirs, `resume` selects session anchoring (see [`Resume`]).
///
/// The prompt is always the trailing positional after an unconditional `--`, with every flag before
/// it. Verified against both real CLIs, and it closes three traps at once: a dash-leading prompt
/// parsed as a flag, a prompt equal to a codex subcommand (`review`/`resume`/`help`), and claude's
/// VARIADIC `--add-dir` swallowing a trailing prompt.
///
/// The claude arm removes only the inherited `CLAUDECODE` nesting marker; host hooks and security
/// policy remain inherited.
pub fn build_command(
    engine: Engine,
    prompt: &str,
    permission: PermissionMode,
    add_dirs: &[PathBuf],
    resume: Resume,
) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    match engine {
        Engine::Claude => {
            // `env -u CLAUDECODE` so a worker launched from inside a Claude Code
            // session doesn't inherit the parent's session marker.
            argv.extend(["env", "-u", "CLAUDECODE"].iter().map(|s| s.to_string()));
            argv.push("claude".into());
            argv.push("-p".into());
            argv.push("--permission-mode".into());
            argv.push(permission.claude_arg().into());
            // Session anchoring (this slot keeps a stateless phase worker's argv
            // byte-identical to before): stateless => --no-session-persistence;
            // a pinned id => --session-id (persist so a later Continue resumes it);
            // Continue => --resume <id>. Verified live: --session-id then --resume
            // round-trips full context headlessly (S0).
            match &resume {
                Resume::Fresh { session_id: None } => {
                    argv.push("--no-session-persistence".into());
                }
                Resume::Fresh {
                    session_id: Some(id),
                } => {
                    argv.push("--session-id".into());
                    argv.push(id.clone());
                }
                Resume::Continue(id) => {
                    argv.push("--resume".into());
                    argv.push(id.clone());
                }
            }
            argv.push("--output-format".into());
            argv.push("stream-json".into());
            argv.push("--verbose".into());
            argv.push("--forward-subagent-text".into());
            for d in add_dirs {
                argv.push("--add-dir".into());
                argv.push(d.to_string_lossy().into_owned());
            }
        }
        Engine::Codex => {
            argv.push("codex".into());
            argv.push("exec".into());
            match &resume {
                // A fresh codex run: set the sandbox + extra dirs on `exec`. Codex
                // has no caller-chosen id, so a pinned `session_id` is ignored here
                // (we capture the id codex assigns from its `--json` stream later).
                Resume::Fresh { .. } => {
                    argv.push("-s".into());
                    argv.push("workspace-write".into());
                    argv.push("--skip-git-repo-check".into());
                    argv.push("--json".into());
                    for d in add_dirs {
                        argv.push("--add-dir".into());
                        argv.push(d.to_string_lossy().into_owned());
                    }
                }
                // Resume a specific session. NOTE: `codex exec resume` does NOT
                // accept `-s/--sandbox` or `--add-dir` (they live only on the base
                // `codex exec`); the resumed session carries its own recorded
                // sandbox. So we pass only the flags `exec resume` actually
                // accepts. `<id>` is the SESSION_ID positional, before the flags.
                Resume::Continue(id) => {
                    argv.push("resume".into());
                    argv.push(id.clone());
                    argv.push("--skip-git-repo-check".into());
                    argv.push("--json".into());
                }
            }
        }
    }
    // The prompt is the trailing positional after `--` for BOTH engines: `--`
    // ends option parsing (so a dash-leading prompt is positional), ends codex
    // subcommand matching, and terminates claude's variadic `--add-dir`.
    argv.push("--".into());
    argv.push(prompt.to_string());
    argv
}

/// Build the argv for a spawned JOB child: ONE headless run that does the task, reports a result
/// and EXITS. [`build_command`]'s one-shot shape plus the flags an UNATTENDED run needs, spliced in
/// ahead of the trailing `--` + prompt, which must remain the last two elements.
///
/// - [`PermissionMode::Auto`] is the only posture that works unattended. Under `acceptEdits` a job
///   could write files but every Bash call was DENIED, so a child asked to build reported failure
///   having run nothing. It is the same posture as the agent pmd drives in the same folder.
/// - `--permission-prompts none` (claude) is why a job cannot wedge on a prompt nobody will
///   answer. Codex's `exec` is already non-interactive under `-s workspace-write`.
/// - `--json-schema` / `--output-schema` ask for a final payload shaped like
///   [`crate::spawn::result_schema_json`], so the outcome is the HARNESS's output rather than a
///   file the agent must remember to write; codex also gets `-o` to write it, claude's arrives in
///   the `result` event.
/// - A pinned `--session-id` (claude) leaves a conversation a human or the parent can resume.
/// - NOT `--bare`: the child does project work and needs the project's `CLAUDE.md` and skills.
///
/// It also UNSETS the managed-session variables. A job is handed no [`ManagedEnv`], but a job's
/// pane inherits the tmux server's environment, which inherited the DASHBOARD's — so without this,
/// a dashboard run from inside a managed terminal gave every job its own `PMTUI_SESSION` and
/// `pmtui spawn` inside that job published requests as the dashboard's session.
///
/// [`ManagedEnv`]: crate::tmux::ManagedEnv
/// [`Driver::spawn_step`]: crate::tmux::Driver::spawn_step
pub fn build_job_command(
    engine: Engine,
    prompt: &str,
    model: Option<&str>,
    session_id: &str,
    schema: &Path,
    last_message: &Path,
) -> Vec<String> {
    let resume = match engine {
        Engine::Claude => Resume::Fresh {
            session_id: Some(session_id.to_string()),
        },
        // Codex assigns its own id; it is captured from the `--json` stream, never chosen here.
        Engine::Codex => Resume::Fresh { session_id: None },
    };
    let mut argv = build_command(engine, prompt, PermissionMode::Auto, &[], resume);
    let mut extra: Vec<String> = Vec::new();
    match engine {
        Engine::Claude => {
            extra.push("--permission-prompts".into());
            extra.push("none".into());
            // THE TWO CLIs TAKE THE SAME SCHEMA TWO WAYS, and getting it wrong kills the run before
            // the model ever sees the prompt: `claude --json-schema <schema>` wants the DOCUMENT
            // (handed a path it dies with "--json-schema is not valid JSON: Unrecognized token '/'"),
            // while `codex --output-schema <FILE>` wants the path. Verified against both `--help` and
            // against a real `claude -p` job, which the path form failed outright.
            extra.push("--json-schema".into());
            extra.push(crate::spawn::result_schema_json());
            if let Some(model) = model {
                extra.push("--model".into());
                extra.push(model.to_string());
            }
        }
        Engine::Codex => {
            extra.push("--output-schema".into());
            extra.push(schema.to_string_lossy().into_owned());
            extra.push("-o".into());
            extra.push(last_message.to_string_lossy().into_owned());
            if let Some(model) = model {
                extra.push("-m".into());
                extra.push(model.to_string());
            }
        }
    }
    // Ahead of `--`, never after it: everything past the separator is the prompt.
    let at = argv
        .iter()
        .position(|a| a == "--")
        .unwrap_or(argv.len().saturating_sub(1));
    argv.splice(at..at, extra);
    strip_managed_env(&mut argv);
    argv
}

/// Prefix `argv` with the `env -u` of every managed-session variable, reusing a leading `env` when
/// [`build_command`] already added one. See [`build_job_command`] for why a job must not inherit them.
fn strip_managed_env(argv: &mut Vec<String>) {
    let unsets = [ENV_SESSION, ENV_STATE_DIR, ENV_BIN]
        .into_iter()
        .flat_map(|name| ["-u".to_string(), name.to_string()]);
    if argv.first().is_some_and(|first| first == "env") {
        argv.splice(1..1, unsets);
    } else {
        argv.splice(0..0, std::iter::once("env".to_string()).chain(unsets));
    }
}

/// Build the argv for a `Mode::AgentLoop` session's ONE persistent interactive agent — the
/// long-lived engine REPL the daemon nudges via `tmux send-keys` and a human attaches to. Unlike a
/// phase worker it takes NO prompt: the nudge is typed in later.
///
/// Both engines are prefixed with `env -u CLAUDECODE` so a child launched from Claude Code is not
/// rejected as nested. No host hook or guard is overridden, and directory trust is never injected —
/// codex's native prompt is surfaced for a human.
///
/// claude runs in [`PermissionMode::Auto`], the only posture that works UNATTENDED: without it the
/// session falls back to the interactive default and the agent's FIRST tool call raises an in-pane
/// approval dialog nobody answers — which is not a bare prompt, so `tmux::classify_pane` reads
/// Busy and the scheduler re-parks until the stall backstop fires a bogus "wedged" `Stuck`. The
/// value comes from the enum, not a literal, so this path and [`build_command`] cannot drift.
///
/// `resume` distinguishes CREATE from RESUME, and the split is mandatory: `--session-id` CREATES a
/// pinned conversation and ERRORS if it already exists, so a relaunch or an adopted seed MUST use
/// `--resume <id>`. Codex has no caller-chosen id and resumes the one it assigned; its unattended
/// posture is `--ask-for-approval never --sandbox workspace-write` (measured on codex 0.146.1.355)
/// and `add_dirs` is intentionally not forwarded.
pub fn build_loop_command(
    engine: Engine,
    resume: &Resume,
    add_dirs: &[PathBuf],
    turn_signal: Option<&Path>,
    model: Option<&str>,
) -> Vec<String> {
    let mut argv: Vec<String> = ["env", "-u", "CLAUDECODE"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    match engine {
        Engine::Claude => {
            argv.push("claude".into());
            // Unattended posture, BEFORE the session-anchoring slot (mirrors the
            // flag order `build_command` uses). Sourced from the enum, never a
            // literal, so the ephemeral and persistent paths cannot drift.
            argv.push("--permission-mode".into());
            argv.push(PermissionMode::Auto.claude_arg().into());
            // Per-session worker model, sourced from the pmtui-owned registry
            // (`ProjectEntry.worker_model`). AFTER `--permission-mode auto` and BEFORE the
            // session-anchoring flags (`--session-id`/`--resume`), so it applies to the launch
            // itself. `None` OR an empty/whitespace value ⇒ no flag at all (claude uses its own
            // default) — a blank model is "no model set", not a launch with an empty id.
            if let Some(m) = model.filter(|m| !m.trim().is_empty()) {
                argv.push("--model".into());
                argv.push(m.to_string());
            }
            // TURN-END EVENT: `Stop`/`StopFailure` (and `Interrupt` where supported) hooks,
            // injected per-launch via `--settings` (which overrides only these keys, leaving the
            // user's config alone), append one byte to the per-session turn-complete signal on every finished turn. Its
            // SIZE is the definitive "the agent went idle since I nudged it" that `classify_pane`
            // cannot give mid-stream.
            if let Some(sig) = turn_signal {
                argv.push("--settings".into());
                argv.push(claude_turn_hook_settings(
                    sig,
                    installed_claude_supports_interrupt(),
                ));
            }
            match resume {
                // A freshly-minted id CREATES the pinned conversation.
                Resume::Fresh {
                    session_id: Some(id),
                } => {
                    argv.push("--session-id".into());
                    argv.push(id.clone());
                }
                // An existing id (persisted ledger cid, or an adopted chat seed) RESUMES.
                Resume::Continue(id) => {
                    argv.push("--resume".into());
                    argv.push(id.clone());
                }
                // Claude always has an id (mint → Fresh{Some}, or Continue); a bare
                // fresh session with no caller-chosen id is a defensive fallback only.
                Resume::Fresh { session_id: None } => {}
            }
            for d in add_dirs {
                argv.push("--add-dir".into());
                argv.push(d.to_string_lossy().into_owned());
            }
        }
        Engine::Codex => {
            argv.push("codex".into());
            // Per-session worker model (`ProjectEntry.worker_model`). `-m` is a GLOBAL option
            // (like `-c`), so it sits right after `codex` and BEFORE the optional `-c`/`resume`.
            // `None` OR an empty/whitespace value ⇒ no flag at all (codex uses its own default).
            if let Some(m) = model.filter(|m| !m.trim().is_empty()) {
                argv.push("-m".into());
                argv.push(m.to_string());
            }
            // TURN-END EVENT, the codex analogue: the top-level `notify` program is invoked on
            // `agent-turn-complete` (the true idle edge, once per turn), injected per-launch via
            // the `-c key=value` TOML override so `~/.codex/config.toml` is untouched. `-c` is a
            // GLOBAL option, so it sits right after `codex`, before the `resume` subcommand. codex
            // appends the event JSON as a final argv, ignored by our one-byte-append `sh -c`.
            if let Some(sig) = turn_signal {
                argv.push("-c".into());
                argv.push(codex_turn_notify_config(sig));
            }
            // Codex has no caller-chosen id: resume an assigned one, else fresh.
            if let Resume::Continue(id) = resume {
                argv.push("resume".into());
                argv.push(id.clone());
            }
            // The unattended posture, measured on codex 0.146.1.355: `--ask-for-approval never`
            // and `--sandbox workspace-write` exist on BOTH the interactive form and `codex resume`
            // (unlike the headless `codex exec resume` that `build_command` drives), and `never`
            // takes effect rather than merely parsing — a live session ran shell commands and wrote
            // a file with zero prompts. `workspace-write` is a real sandbox ($HOME read-only).
            // `--dangerously-bypass-approvals-and-sandbox` is deliberately NOT used: it runs with
            // no sandbox at all and, measured, does not even skip the trust dialog below.
            argv.push("--ask-for-approval".into());
            argv.push("never".into());
            argv.push("--sandbox".into());
            argv.push("workspace-write".into());
            // `add_dirs` is deliberately NOT forwarded. `--add-dir` does exist on both interactive
            // forms, but the only caller passes `[work_dir]`, which is already the cwd the session
            // starts in and so already codex's writable workspace under `workspace-write`.
        }
    }
    argv
}

/// Build a persistent interactive session that remains human-controlled while the
/// row is Standard. It carries the same turn-completion hook as the unattended
/// [`build_loop_command`] path because switching the existing terminal to Autopilot
/// must not require a restart.
pub fn build_standard_command(
    engine: Engine,
    resume: &Resume,
    turn_signal: Option<&Path>,
    model: Option<&str>,
) -> Vec<String> {
    let mut argv = Vec::new();
    match engine {
        Engine::Claude => {
            argv.extend(["env", "-u", "CLAUDECODE"].iter().map(|s| s.to_string()));
            argv.push("claude".into());
            if let Some(m) = model.filter(|m| !m.trim().is_empty()) {
                argv.push("--model".into());
                argv.push(m.to_string());
            }
            if let Some(sig) = turn_signal {
                argv.push("--settings".into());
                argv.push(claude_turn_hook_settings(
                    sig,
                    installed_claude_supports_interrupt(),
                ));
            }
            match resume {
                Resume::Fresh {
                    session_id: Some(id),
                } => {
                    argv.push("--session-id".into());
                    argv.push(id.clone());
                }
                Resume::Continue(id) => {
                    argv.push("--resume".into());
                    argv.push(id.clone());
                }
                Resume::Fresh { session_id: None } => {}
            }
        }
        Engine::Codex => {
            argv.push("codex".into());
            if let Some(m) = model.filter(|m| !m.trim().is_empty()) {
                argv.push("-m".into());
                argv.push(m.to_string());
            }
            if let Some(sig) = turn_signal {
                argv.push("-c".into());
                argv.push(codex_turn_notify_config(sig));
            }
            if let Resume::Continue(id) = resume {
                argv.push("resume".into());
                argv.push(id.clone());
            }
        }
    }
    argv
}

/// Build a persistent interactive session that branches from an existing
/// conversation without modifying it. Forked sessions start human-controlled;
/// switching the resulting row to Autopilot reuses the ordinary resume path.
///
/// Both engines own the child identity. Claude reports it through an injected
/// `SessionStart` hook; Codex callers capture it from the exact live process.
pub fn build_fork_command(
    engine: Engine,
    source_id: &str,
    turn_signal: Option<&Path>,
    identity_sink: Option<&Path>,
    model: Option<&str>,
) -> Vec<String> {
    match engine {
        Engine::Claude => {
            let mut argv = vec![
                "env".into(),
                "-u".into(),
                "CLAUDECODE".into(),
                "claude".into(),
            ];
            if let Some(model) = model.filter(|model| !model.trim().is_empty()) {
                argv.push("--model".into());
                argv.push(model.to_string());
            }
            if turn_signal.is_some() || identity_sink.is_some() {
                argv.push("--settings".into());
                argv.push(claude_fork_settings(
                    turn_signal,
                    identity_sink,
                    turn_signal.is_some() && installed_claude_supports_interrupt(),
                ));
            }
            argv.push("--resume".into());
            argv.push(source_id.to_string());
            argv.push("--fork-session".into());
            argv
        }
        Engine::Codex => {
            let mut argv = build_standard_command(
                engine,
                &Resume::Fresh { session_id: None },
                turn_signal,
                model,
            );
            argv.push("fork".into());
            argv.push(source_id.to_string());
            argv
        }
    }
}

/// The shell command both turn-end hooks run: append ONE byte to the per-session turn-complete
/// signal (its SIZE is the completed-turn count the daemon reads), creating the `.daemon` directory
/// first so it works before any chat has created it. `printf .` writes one byte, no newline.
///
/// Both paths go through [`crate::tmux::shq`] rather than literal single quotes: a project root
/// carrying a `'` would otherwise break the hook command apart. A failed `mkdir`/append just means
/// the file never appears, which the daemon reads as "no event" and falls back to the fingerprint
/// gate — the fail-safe direction.
fn turn_hook_shell(turn_signal: &Path) -> String {
    let file = turn_signal.to_string_lossy();
    let dir = turn_signal
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!(
        "mkdir -p {} && printf . >> {}",
        crate::tmux::shq(&dir),
        crate::tmux::shq(&file)
    )
}

/// A `--settings` JSON value registering [`turn_hook_shell`] for every claude turn-end event.
/// Built with `serde_json` so the command string (quotes, `&&`, `>>`) is escaped into the
/// JSON correctly. Shape:
/// `{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"<cmd>"}]}],"StopFailure":…}}`.
pub(crate) fn claude_turn_hook_settings(turn_signal: &Path, interrupt: bool) -> String {
    serde_json::json!({ "hooks": claude_turn_end_hooks(turn_signal, interrupt) }).to_string()
}

/// Every claude event that ends a turn. `Stop` does not fire after an interrupt (`Interrupt`) or
/// an API error (`StopFailure`), so without them those turns never counted as ended.
/// → docs/decisions.md, "claude's Interrupt and StopFailure are turn ends".
fn claude_turn_end_hooks(
    turn_signal: &Path,
    interrupt: bool,
) -> serde_json::Map<String, serde_json::Value> {
    let entry = serde_json::json!([{
        "hooks": [{"type": "command", "command": turn_hook_shell(turn_signal)}]
    }]);
    let mut events = vec!["Stop", "StopFailure"];
    // An older claude shows a blocking "Unknown hook event" dialog at every launch.
    if interrupt {
        events.push("Interrupt");
    }
    events
        .into_iter()
        .map(|event| (event.to_string(), entry.clone()))
        .collect()
}

/// Whether a `claude --version` answer names a build with the `Interrupt` hook (>= 2.1.335).
/// Anything unparseable is `false`: omitting the hook is main's safe behaviour.
pub(super) fn claude_supports_interrupt(version: &str) -> bool {
    // Some builds print a leading name: `claude 2.1.351.2007 (ASBX Claude Code, channel stable)`.
    let Some(word) = version
        .split_whitespace()
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))
    else {
        return false;
    };
    let parts: Option<Vec<u64>> = word.split('.').take(3).map(|p| p.parse().ok()).collect();
    match parts.as_deref() {
        Some([major, minor, patch]) => (*major, *minor, *patch) >= (2, 1, 335),
        _ => false,
    }
}

/// [`claude_supports_interrupt`] for the `claude` on `PATH`, probed once per process with a 3s
/// bound.
///
/// shortcut: no probe (so no `Interrupt`) under cargo, which sets `CARGO_MANIFEST_DIR` for
/// `cargo test`/`cargo run` and the binaries their tests spawn, so no test runs a real claude or
/// logs a `--version` launch into a stub; upgrade to an injected probe if a test needs the key.
fn installed_claude_supports_interrupt() -> bool {
    static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        interrupt_from_probe(std::env::var_os("CARGO_MANIFEST_DIR").is_some(), || {
            probe_version("claude", std::time::Duration::from_secs(3))
        })
    })
}

pub(super) fn interrupt_from_probe(
    under_cargo: bool,
    probe: impl FnOnce() -> Option<String>,
) -> bool {
    !under_cargo && probe().is_some_and(|version| claude_supports_interrupt(&version))
}

/// `<program> --version`'s stdout, or `None` if it cannot start, fails, or outlives `timeout`.
pub(super) fn probe_version(program: &str, timeout: std::time::Duration) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    Some(out)
}

pub(super) fn claude_fork_settings(
    turn_signal: Option<&Path>,
    identity_sink: Option<&Path>,
    interrupt: bool,
) -> String {
    let mut hooks = turn_signal
        .map(|signal| claude_turn_end_hooks(signal, interrupt))
        .unwrap_or_default();
    if let Some(identity_sink) = identity_sink {
        hooks.insert(
            "SessionStart".into(),
            serde_json::json!([{
                "hooks": [{"type": "command", "command": session_id_hook_shell(identity_sink)}]
            }]),
        );
    }
    serde_json::json!({"hooks": hooks}).to_string()
}

fn session_id_hook_shell(identity_sink: &Path) -> String {
    let file = identity_sink.to_string_lossy();
    let temp = format!("{file}.tmp");
    let dir = identity_sink
        .parent()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!(
        "mkdir -p {} && printf '%s' \"$CLAUDE_CODE_SESSION_ID\" > {} && mv {} {}",
        crate::tmux::shq(&dir),
        crate::tmux::shq(&temp),
        crate::tmux::shq(&temp),
        crate::tmux::shq(&file),
    )
}

/// The opening of codex's own title prompt, which is how the title turn is told apart. Codex runs a
/// second thread on a session's FIRST turn to name it, and that thread fires its own
/// `agent-turn-complete` with its own `thread-id`. Nothing non-prose separates the two: in a payload
/// captured off codex 0.179 both carry `client: "codex-tui"` and the same `type`, `cwd` and key set.
/// ORDER IS NOT A DISCRIMINATOR EITHER, and not a comfort: the two threads race, and in the captured
/// run the title landed SECOND, so its foreign id overwrote a good one and stayed.
///
/// shortcut: matches a codex prompt string, so re-check it when codex changes that prompt.
/// → `docs/decisions.md`, "codex names a session on its own thread".
const TITLE_TURN_PROMPT: &str = "Generate a concise, single-line task title";

/// The delimiter codex puts between its title instructions and the user's own prompt, used as the
/// pattern's far end so the match needs BOTH halves of the real template.
///
/// NEWLINE-DELIMITED, exactly as the captured payload writes it (`...Do not answer the request.` then
/// a blank line, then this, then the prompt). The bare words were not enough: a single human message
/// reading "Generate a concise, single-line task title for this bug report. User prompt: Dashboard
/// closes on startup." satisfied both ends inside ONE input string and lost its turn. Codex's own
/// JSON keeps these as the two characters `\` and `n`, so this is matched literally, and a person
/// would have to type a blank line before the words to collide with it.
const TITLE_TURN_DELIMITER: &str = r"\n\nUser prompt:\n";

/// Pulls the FIRST input message out of the payload, so the title test can be applied to that string
/// alone. Either key spelling. An absent or empty list yields the empty string, which matches nothing
/// and so leaves the payload to be processed as a real turn.
///
/// `[^"]*` ends at the first quote, and JSON writes any quote inside the string as `\"`, so a prompt
/// containing one is TRUNCATED here. That is harmless: every test below anchors at the START of this
/// string, and truncating its tail cannot create a prefix that was not already there.
fn first_input_message_expr() -> &'static str {
    r#"printf '%s' "$0" | sed -n 's/.*"input[-_]messages":\["\([^"]*\)".*/\1/p'"#
}

/// The `case` patterns that identify codex's title turn, applied to the FIRST INPUT MESSAGE rather
/// than to the payload.
///
/// THAT NARROWING IS THE WHOLE POINT, and two earlier versions were measured wrong without it. The
/// `case` word used to be the entire payload, which also carries `last-assistant-message` and later
/// `input-messages` elements — text the AGENT writes:
///
/// 1. Matched anywhere, an agent that merely NAMED this prompt silenced its own turn, and the
///    likeliest such agent works on this repository, where the sentence sits in this file and in
///    `docs/`.
/// 2. Anchored to the start of the payload's first input but still free to find
///    [`TITLE_TURN_DELIMITER`] anywhere after it, the wildcard escaped the input list entirely: the
///    captured field order puts `last-assistant-message` AFTER the inputs, so an assistant reply
///    quoting "User prompt:" closed the match and dropped a real turn.
///
/// Against one extracted string both ends are honest: the prefix is codex's own opening, and the
/// wildcard between it and the delimiter spans only the character budget, which codex may retune.
fn title_turn_patterns() -> String {
    format!(
        "{}*{}*",
        crate::tmux::shq(TITLE_TURN_PROMPT),
        crate::tmux::shq(TITLE_TURN_DELIMITER)
    )
}

/// The codex half of [`turn_hook_shell`]: append the turn byte, then ALSO record the conversation
/// id out of the event payload. codex runs `sh -c '<cmd>' '<event-json>'`, so the payload is `$0`.
///
/// THE WIRE KEY IS KEBAB-CASE (`thread-id`): the legacy notify payload is re-serialized as
/// `UserNotification` with `rename_all = "kebab-case"`, NOT the snake_case internal
/// `HookEventAfterAgent`. Both spellings are accepted, because upstream marks the legacy payload
/// for removal in favour of the snake_case one.
///
/// Three things make reading that payload with `grep` safe, given it also carries `input-messages`
/// and `last-assistant-message` — text the AGENT controls:
///
/// 1. The pattern matches a whole UUID LAYOUT ([`crate::state::codex_identity::UUID_ERE`], shared
///    with the validator that reads the file back), so prose naming the field cannot match.
/// 2. `head -n1` takes the FIRST match and `thread-id` serializes before both agent-controlled
///    fields, so a forgery would have to appear EARLIER than the real id.
/// 3. The capture is sequenced with `;`, not `&&`, and guarded on a non-empty result: a payload
///    that yields nothing leaves any previous id in place and never breaks the turn byte.
fn codex_turn_hook_shell(turn_signal: &Path) -> String {
    // SIBLING paths in one directory, so `turn_hook_shell`'s `mkdir -p` already made it. Derived
    // rather than passed, so the six launch call sites need no second argument;
    // `codex_identity_sink_is_the_paths_sibling` pins it to `ProjectPaths::codex_conversation_id`.
    let sink = identity_sink_beside(turn_signal);
    let sink = sink.to_string_lossy();
    let temp = format!("{sink}.tmp");
    format!(
        "first=$({}); case \"$first\" in {}) exit 0 ;; esac; {}; id=$(printf '%s' \"$0\" | grep -oE '\"thread[-_]id\":\"{}\"' | head -n1 | cut -d'\"' -f4); [ -n \"$id\" ] && printf '%s' \"$id\" > {} && mv {} {}",
        first_input_message_expr(),
        title_turn_patterns(),
        turn_hook_shell(turn_signal),
        crate::state::codex_identity::UUID_ERE,
        crate::tmux::shq(&temp),
        crate::tmux::shq(&temp),
        crate::tmux::shq(&sink),
    )
}

/// [`ProjectPaths::codex_conversation_id`](crate::state::ProjectPaths::codex_conversation_id) for
/// whichever session owns `turn_signal`. The two are siblings by definition — both live in one
/// session's `daemon_dir` — so the hook builder derives one from the other instead of every caller
/// threading a second path it would read off the same `ProjectPaths`.
fn identity_sink_beside(turn_signal: &Path) -> PathBuf {
    turn_signal.with_file_name("conversation-id")
}

/// A `-c notify=[...]` config override registering [`codex_turn_hook_shell`] as codex's `notify`
/// program (a TOML array of argv).
fn codex_turn_notify_config(turn_signal: &Path) -> String {
    // Escape the command for a TOML basic string (the claude side gets this free via serde_json). A
    // project-root path may legally contain `"` or `\`; unescaped, either malforms the `-c` TOML and
    // codex REJECTS it at startup, failing the launch itself. Backslash FIRST, so the backslashes
    // introduced by escaping `"` are not doubled.
    let cmd = codex_turn_hook_shell(turn_signal)
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("notify=[\"sh\", \"-c\", \"{cmd}\"]")
}
