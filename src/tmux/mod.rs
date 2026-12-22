//! tmux Driver: how the daemon spawns a coordinator step in its own detached tmux session, checks
//! liveness, captures a diagnostic tail, and reaps it. `real` shells out to `tmux`; `fake` is the
//! in-memory double the unit tests drive (not a doc link: it is `#[cfg(test)]`).
//!
//! One seam per file: `driver` is the trait, `launch` the typed vocabulary of an interactive
//! launch, `activity` and `dialog` the pure pane-text heuristics, `send_gate` what pmtui's `s`
//! reads beyond them, `send_text` the nudge sanitizer, `session_names` the per-family names. Every
//! item is re-exported here, so every `tmux::<Item>` path outside this module keeps resolving.

mod activity;
mod codex;
mod dialog;
mod dialog_keys;
mod driver;
mod launch;
mod orphan_client;
mod real;
mod send_gate;
mod send_text;
mod session_names;

#[cfg(test)]
pub mod fake;

#[cfg(test)]
mod tests;

pub use activity::{
    PaneActivity, classify_pane, has_composer, has_composer_in_tail, progress_fingerprint,
};
// The heartbeat confirmation gate's content-stability helper. `pub` (not `pub(crate)`)
// because pmtui — a SEPARATE crate from this lib — runs the same two-observation gate
// read-only in its refresh to tell a working Standard agent from one idle at its prompt.
pub use activity::idle_fingerprint;
pub use dialog::{
    PaneDialog, PaneDialogClass, PaneDialogMode, classify_dialog, dialog_option_is_concrete,
};
pub use driver::{
    DoneSignal, Driver, Liveness, Observation, ServerAnswer, StepHandle, observe, read_done_signal,
};
pub use launch::{
    ENV_BIN, ENV_REGISTRY, ENV_SESSION, ENV_STATE_DIR, LaunchError, LaunchOutcome, ManagedEnv,
    pmtui_bin_for_current_process,
};
pub use real::{LAUNCH_COMMAND_MAX_BYTES, SUBMIT_UNPROVEN, TmuxDriver, launch_command};
// POSIX shell escaping, shared with `worker::launch`'s turn-hook builder so a project
// root with a shell metacharacter can't malform the hook command — and with
// `crate::remote`, where it is what keeps an ssh command's words from re-splitting on the
// far side. ONE quoter: two would eventually disagree about a quote.
pub(crate) use real::shq;
pub use send_gate::{
    classify_pane_styled, claude_draft_in_box, codex_draft_in_box, feedback_survey,
    pane_is_executing, styled_activity, unstyled,
};
pub use send_text::sanitize_send_text;
pub use session_names::{job_session_name, session_name, supervisor_session_name};
