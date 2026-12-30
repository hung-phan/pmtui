//! The LLM supervisor boundary: how the harness asks a read-only decider what a worker should do
//! about an ordinary decision, and how it refuses to trust the answer.
//!
//! It is consulted only after typed policy has excluded explicit human-owned effects, and
//! eligibility is not approval: a validated verdict is required before one stop auto-flows. Every
//! rule is enforced by a PURE function that never types anything on `Err`.
//!
//! 1. An INDEX, never option text. The supervisor picks `option_index` and the text that reaches
//!    the worker is `Consult::options[index]` — the harness's own string — so a hallucinated
//!    option is unrepresentable and the only failure is [`Refusal::IndexOutOfRange`].
//! 2. No `kind`, `risk_class` or `tier` from the supervisor. A refusal carries no kind; the caller
//!    forces [`crate::pmstate::StopKind::Capability`], which forces `Hard`, which escalates on
//!    BOTH tiers. (`WorkerStuck` would floor to `Medium`, and `(Autopilot, Medium) => AutoFlow` —
//!    it would auto-approve the very thing being refused.)
//! 3. ALL C0/C1 bytes rejected on outgoing text, not just newlines — see
//!    [`has_forbidden_control_bytes`].
//! 4. Explicit external, irreversible or privileged worker effects escalate before this module is
//!    called. Native terminal dialogs carry no such metadata, so they keep a separate lexical
//!    guard.
//! 5. The question/options are text the WORKER produced and may be aimed at the supervisor, so
//!    they are passed as DATA inside a NONCE-DERIVED fence the worker cannot guess or close, and
//!    the nonce must be echoed back ([`Refusal::MissingNonce`] / [`Refusal::WrongNonce`]).
//! 6. Every failure is `Err(Refusal)` and the caller escalates. No silent retry, no canned
//!    fallback.
//!
//! TRUST ASYMMETRY: supervisor-authored fields (`text`, `reason`) are REJECTED on any control
//! byte; harness-quoted worker text is SANITIZED instead, because rejecting there would let a
//! worker disable the feature with one tab. [`apply_text`] re-checks the FINAL assembled bytes.
//!
//! One stage per file, in consult order: `preflight` ("should we ask at all?" plus the kill
//! switch), `consult` (what one question IS), `prompt` (the bytes the supervisor sees), `reply`
//! (output -> [`Verdict`] or [`Refusal`]), `pane_text` (rules about text typed at a live pane).

mod consult;
mod pane_text;
mod preflight;
mod prompt;
mod reply;

#[cfg(test)]
mod tests;

pub use consult::{Consult, Grant, clamp_directive, clamp_goal, clamp_situation};
pub use pane_text::{
    apply_text, flatten_to_one_line, has_forbidden_control_bytes, sanitize_control_bytes, text_hash,
};
pub use preflight::{hard_floor_hit, hard_floor_hit_in, supervisor_enabled};
pub use prompt::{OUTPUT_SCHEMA, SUPERVISOR_SYSTEM_PROMPT, build_consult_prompt};
pub use reply::{Refusal, Verdict, validate};
