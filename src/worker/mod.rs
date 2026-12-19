//! Phase-worker dispatch (spec §6): the harness builds a phase prompt, launches ONE authenticated
//! `claude`/`codex` CLI session, and parses the worker's machine result. **Worker proposes, harness
//! disposes** — the worker only writes artifacts + its `result.json`; the harness alone validates
//! and commits control state. Spawning reuses `tmux::Driver::spawn_step` (detached, non-blocking),
//! so the daemon sweep never blocks on a worker.
//!
//! `launch` builds the argv for the two shapes that must not drift (the ephemeral headless `-p`
//! worker and the persistent REPL the daemon nudges); `result` is the agent-authored proposal
//! schema; `supervisor` is the deliberately different third shape — one model-pinned consult.

mod launch;
mod result;
mod supervisor;

#[cfg(test)]
pub(crate) use launch::claude_turn_hook_settings;
pub use launch::{
    PermissionMode, Resume, build_command, build_fork_command, build_job_command,
    build_loop_command, build_standard_command, turn_hook_enabled,
};
pub use result::{EffectAuthority, EffectReversibility, EffectScope, StopDraft, StopEffect};
pub use supervisor::{
    SUPERVISOR_BUDGET_USD_ENV, SUPERVISOR_CODEX_MODEL_ENV, SUPERVISOR_MODEL, SUPERVISOR_MODEL_ENV,
    build_supervisor_command, build_supervisor_command_codex,
};
#[cfg(test)]
mod tests;
