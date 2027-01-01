//! The supervisor consult: one headless, model-pinned, clock-bounded `claude` that is
//! handed a goal plus a worker's question and returns small JSON. Separate from
//! [`super::launch`] because it is a deliberately different shape — one JSON envelope
//! rather than a token stream — with its own model pin and spend knob, and every flag
//! here was measured against the installed CLI rather than assumed.

use super::launch::PermissionMode;

/// The model the SUPERVISOR consult is pinned to (m20). See
/// [`build_supervisor_command`] for why an explicit full id is mandatory and why this
/// particular one; override with `PM_SUPERVISOR_MODEL` for a different deployment.
pub const SUPERVISOR_MODEL: &str = "global.anthropic.claude-sonnet-4-6";

/// Env var overriding [`SUPERVISOR_MODEL`] — the id that resolves is deployment
/// specific (see [`build_supervisor_command`]), so it must be changeable without a
/// rebuild.
pub const SUPERVISOR_MODEL_ENV: &str = "PM_SUPERVISOR_MODEL";

/// Env var setting a per-consult spend ceiling (`claude --max-budget-usd`). UNSET BY DEFAULT, so no
/// cap is passed at all.
///
/// A default cap is actively harmful, not merely conservative: hitting it produces a TRUNCATED
/// consult, which the harness reads as an unparseable reply, which becomes a `Capability`
/// escalation and a step toward the refusal latch — so a low ceiling silently converts "the
/// supervisor was thinking" into "wake the human", and no escalation text names it. Runaway spend
/// is still bounded by the shell `timeout` and the harness's reap deadline.
pub const SUPERVISOR_BUDGET_USD_ENV: &str = "PM_SUPERVISOR_BUDGET_USD";

/// Env pinning the CODEX decider's model (parallel to [`SUPERVISOR_MODEL_ENV`]). UNSET BY
/// DEFAULT — unlike claude, `codex exec` resolves a model on its own (verified live: it ran on
/// `openai.gpt-5.5` with no `-m`), so we pass `-m` only when the operator names one, rather than
/// inventing a default id that is wrong on another deployment.
pub const SUPERVISOR_CODEX_MODEL_ENV: &str = "PM_SUPERVISOR_CODEX_MODEL";

/// Runs its arguments under `timeout` where that exists, and directly where it does not.
///
/// macOS ships no `timeout`, so naming it as the program made every consult there exit 127. Without
/// it the harness's own reap deadline is the bound.
/// → `docs/decisions.md`, "a consult starts on a machine with no `timeout`".
const BOUNDED_RUN: &str = "command -v timeout >/dev/null 2>&1 && exec timeout \"$@\"; \
     shift 3; exec \"$@\"";

/// The argv prefix that bounds a consult; the engine's own argv follows it.
fn bounded_run(timeout_s: u64, kill_grace_s: u64) -> [String; 7] {
    [
        "/bin/sh".into(),
        "-c".into(),
        BOUNDED_RUN.into(),
        "consult".into(),
        "-k".into(),
        kill_grace_s.to_string(),
        timeout_s.to_string(),
    ]
}

/// Build the argv for ONE supervisor consult: a headless, model-pinned, shell-timeout-bounded
/// `claude` that reads a goal plus a worker's question and returns one JSON object.
///
/// Deliberately NOT [`build_command`], which hardcodes `--output-format stream-json` — a token
/// stream, the wrong shape entirely.
///
/// - `--model` MUST be a fully qualified id. Measured on this deployment
///   (`CLAUDE_CODE_USE_BEDROCK=1`): `haiku`/`sonnet` were ignored and ran on the ambient
///   `claude-opus-5`, and `total-nonsense-model-xyz` produced no error at all. Worth re-measuring
///   on another deployment — hence [`SUPERVISOR_MODEL_ENV`].
/// - `--bare` is where the cost goes: 45,508 input tokens and $0.291 without it, 1,574 with. It
///   also shrinks the injection surface (no auto-discovered CLAUDE.md or MCP tools).
/// - There is NO `--max-turns` on this CLI, so `timeout -k <grace> <secs>` bounds it where the
///   machine has one. The caller enforces its own reap deadline in Rust too, because a headless
///   `claude -p` has been measured hanging 180 seconds.
/// - A missing `claude` is NOT a spawn error: `argv[0]` is `env`, which exits 127. It surfaces as a
///   non-zero exit / empty stdout on the consult and must be diagnosed there.
///
/// Claude-only, and unconditionally so even when the worker runs codex: no codex equivalent of
/// this shape is invented.
///
/// [`build_command`]: super::build_command
/// [`build_loop_command`]: super::build_loop_command
pub fn build_supervisor_command(
    model: &str,
    system_prompt: &str,
    schema: &str,
    prompt: &str,
    timeout_s: u64,
    kill_grace_s: u64,
    // `Some` only when the operator set `SUPERVISOR_BUDGET_USD_ENV`; `None` (the default)
    // passes no `--max-budget-usd` at all.
    budget_usd: Option<&str>,
) -> Vec<String> {
    let mut argv: Vec<String> = ["env", "-u", "CLAUDECODE"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    argv.extend(bounded_run(timeout_s, kill_grace_s));
    argv.push("claude".into());
    argv.push("--bare".into());
    argv.push("-p".into());
    argv.push("--model".into());
    argv.push(model.to_string());
    // READ-ONLY, not tool-less. `plan` refuses every write while still permitting reads and
    // searches, which is exactly the posture a decision-maker needs: it can go and check the
    // claim it is being asked about, and it cannot touch the tree the main agent is editing
    // (two writers corrupt it). No tool deny list: a decider that cannot check a fact is guessing.
    argv.push("--permission-mode".into());
    argv.push(PermissionMode::Plan.claude_arg().into());
    argv.push("--disable-slash-commands".into());
    // ONE JSON envelope, not a token stream. `--json-schema` additionally returns the
    // reply pre-validated in `structured_output`; the harness's own validator never
    // assumes the schema was honored (see `crate::advise::validate`).
    argv.push("--output-format".into());
    argv.push("json".into());
    argv.push("--json-schema".into());
    argv.push(schema.to_string());
    argv.push("--no-session-persistence".into());
    // OPT-IN. No flag unless the operator asked for one — see `SUPERVISOR_BUDGET_USD_ENV` for
    // why a default ceiling turns thinking into an escalation.
    if let Some(cap) = budget_usd {
        argv.push("--max-budget-usd".into());
        argv.push(cap.to_string());
    }
    argv.push("--system-prompt".into());
    argv.push(system_prompt.to_string());
    // The prompt is the trailing positional after `--`, for the same three reasons as
    // [`build_command`] (a dash-leading prompt, subcommand shadowing, variadic flags).
    argv.push("--".into());
    argv.push(prompt.to_string());
    argv
}

/// Build the argv for ONE supervisor consult run on codex instead of claude.
///
/// A different shape from [`build_supervisor_command`], because `codex exec` has none of the claude
/// flags that builder leans on (no `--bare`, `--json-schema`, `--output-format json`,
/// `--system-prompt`, `--permission-mode`). So:
/// - `-s read-only` is codex's equivalent of `--permission-mode plan`: it may read the tree (the
///   whole point — it verifies the claim it is judging) but not write it (two writers corrupt it).
/// - The system instructions are PREPENDED into the prompt, since there is no `--system-prompt`.
/// - The verdict is captured with `--output-last-message <path>`: codex writes only its final
///   assistant message there, so the reap reads a clean object rather than scraping the log.
/// - `-m` is passed ONLY when `model` is `Some` — see [`SUPERVISOR_CODEX_MODEL_ENV`].
///
/// Pure over its arguments. Whatever codex emits, [`crate::advise::validate`] re-derives every
/// guarantee, so a non-verdict reply escalates to a human rather than being trusted.
pub fn build_supervisor_command_codex(
    model: Option<&str>,
    system_prompt: &str,
    prompt: &str,
    last_message_path: &str,
    timeout_s: u64,
    kill_grace_s: u64,
) -> Vec<String> {
    let mut argv = bounded_run(timeout_s, kill_grace_s).to_vec();
    argv.extend([
        "codex".into(),
        "exec".into(),
        "-s".into(),
        "read-only".into(),
        "--skip-git-repo-check".into(),
        "--output-last-message".into(),
        last_message_path.to_string(),
    ]);
    if let Some(m) = model {
        argv.push("-m".into());
        argv.push(m.to_string());
    }
    // No --system-prompt on codex: fold it into the prompt head. The prompt is the trailing
    // positional after `--`, same three reasons as the claude builder (dash-leading text,
    // subcommand shadowing, variadic flags).
    argv.push("--".into());
    argv.push(format!("{system_prompt}\n\n{prompt}"));
    argv
}

#[cfg(test)]
mod tests;
