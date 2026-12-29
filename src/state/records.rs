//! The on-disk record schema: every type that is serialized into a `.project-state/`
//! file, its serde defaults, and the typed reads/writes of the well-known files. Schema
//! and accessor belong together because a defaulted field is only half a decision — the
//! other half is what the reader does when the whole file is missing.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::clock::Epoch;

use super::atomic::{read_json_or, write_json_atomic};
use super::paths::ProjectPaths;

/// Per-project autonomy tier — the manual scope baseline (design §8). Two
/// levels: `Standard` (collaborative, the default) and `Autopilot` (hands-off).
///
/// `Standard` is the default in the strong sense: see [`default_autonomy`].
/// The legacy `Guardian` level was removed (it was behaviorally identical to
/// `Standard` — `policy::decide` treated both the same); the `serde(alias)`
/// below keeps any existing on-disk `config.json` carrying `"guardian"` loading
/// as `Standard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Autopilot,
    #[serde(alias = "guardian")]
    Standard,
}

/// Inherent risk of a stop. `Hard` always escalates regardless of tier. The
/// variant order (`Low < Medium < Hard`) is the risk ordering — derived `Ord`
/// lets policy floor a labelled risk to a minimum (e.g. `labelled.max(Medium)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskClass {
    Low,
    Medium,
    Hard,
}

/// Why a step ended, from the daemon's point of view (written to `driver.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitReason {
    Running,
    Clean,
    Failed,
    Timeout,
    CrashNoSignal,
}

/// `config.json` — intake preferences the daemon reads each tick.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// DEFAULTED, and the direction is a safety property: without it a `config.json` that merely
    /// MISSED the field failed to parse, and an unparseable config read as permission to drive
    /// (see `daemon::pmd_drives_row`). A config that PARSES always yields a real tier.
    #[serde(default = "default_autonomy")]
    pub autonomy: Tier,
    #[serde(default = "default_step_timeout_s")]
    pub step_timeout_s: u64,
    #[serde(default = "default_max_failures")]
    pub max_failures: u32,
    #[serde(default = "default_stuck_threshold")]
    pub stuck_threshold: u32,
    #[serde(default = "default_coordinator_lease_s")]
    pub coordinator_lease_s: u64,
    /// The engine the DECIDER (supervisor consult) runs on for THIS session — independent of
    /// the WORKER engine. DEFAULTED to Claude, and the direction of that default is a safety
    /// property, exactly like `autonomy`: the decider auto-approves low-stakes decisions, and
    /// Claude is the validated path the decider benchmark covers. A `config.json` that merely
    /// MISSED this field (written before it existed, or by another tool) must read as Claude,
    /// never silently become codex. `pmtui` is the only writer of this file.
    #[serde(default = "default_decider_engine")]
    pub decider_engine: crate::registry::Engine,
    /// The MODEL the decider runs on for THIS session, launch-ready (claude: stable alias or
    /// provider-specific id; codex: slug). `None` (default) keeps the engine's own default: the
    /// claude arm falls back to
    /// `PM_SUPERVISOR_MODEL`/the `SUPERVISOR_MODEL` const, the codex arm omits `-m`. `pmtui` is
    /// the only writer. Defaulting to `None` keeps every legacy config loading.
    #[serde(default)]
    pub decider_model: Option<String>,
    /// The appointment a human set for this session, or `None`. `pmtui` is the only writer, as for
    /// every field here; the SUPERVISOR READS IT, which is why it lives on the config a human edits
    /// rather than on state the supervisor owns. The fired-day latch is the other half and lives on
    /// [`crate::job::AgentLoopState`], written by pmd: intent and runtime state stay on opposite
    /// sides of the ownership line even though one appointment spans both.
    /// → `docs/decisions.md`, "a schedule is intent, and the day it fired is runtime state".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<Schedule>,
}

/// One daily appointment: a local time of day, and what to do when it arrives.
///
/// THE TIME IS SECONDS OF DAY, not an instant. An instant would drift by an hour across a DST
/// change and keep firing at the wrong clock time until a human retyped it; seconds-of-day is one
/// representation of "when" rather than two, and the occurrence is derived at read time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    /// Seconds after local midnight, `0..86_400`.
    pub at_sod: u32,
    /// What the session is asked to do. Delivered as a child job's task, so it is a complete
    /// instruction and not a reminder: nobody is at that terminal to interpret it.
    pub task: String,
}

/// `control.json` — pmtui-owned requests that pmd applies to its ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    #[serde(default)]
    pub human_cadence_s: Option<u64>,
    #[serde(default)]
    pub wake_generation: u64,
}

pub fn read_control(paths: &ProjectPaths) -> Result<Control> {
    read_json_or(&paths.control(), Control::default())
}

pub fn write_control(paths: &ProjectPaths, control: &Control) -> Result<()> {
    write_json_atomic(&paths.control(), control)
}
/// `Standard` — autopilot OFF — because a config that does not SAY it wants hands-off
/// driving has not asked for it. Silence is not consent for a daemon that types into a live
/// agent session.
fn default_autonomy() -> Tier {
    Tier::Standard
}
fn default_step_timeout_s() -> u64 {
    1800
}
fn default_max_failures() -> u32 {
    3
}
fn default_stuck_threshold() -> u32 {
    3
}
fn default_coordinator_lease_s() -> u64 {
    1860
}
/// `Claude` — the decider's validated default. See the field doc: a config that does not SAY
/// codex has not asked for it, and the decider auto-approves, so silence must fall to the path
/// the benchmark covers.
fn default_decider_engine() -> crate::registry::Engine {
    crate::registry::Engine::Claude
}

impl Config {
    /// The renewed lease must outlast a step's hard timeout by a margin, so a
    /// killed pass can't hold a stale lease past the next spawn (spec §9).
    pub fn validate(&self) -> Result<(), String> {
        let minimum_lease = self
            .step_timeout_s
            .checked_add(60)
            .ok_or_else(|| "step_timeout_s is too large to add the 60s lease margin".to_string())?;
        if self.coordinator_lease_s < minimum_lease {
            return Err(format!(
                "coordinator_lease_s ({}) must be >= step_timeout_s + 60 ({})",
                self.coordinator_lease_s, minimum_lease
            ));
        }
        Ok(())
    }
}

/// `driver.json` — daemon-owned observations + the in-flight crash-recovery
/// handle. Written before spawn (`exit_reason: Running`) and updated on
/// termination. The daemon is the sole writer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverState {
    /// Which `step.json.id` this record describes.
    pub step_id: u64,
    /// tmux session name the daemon owns for this step.
    pub pane: String,
    pub spawned_at: Epoch,
    /// Frozen at spawn = spawned_at + step_timeout_s.
    pub deadline: Epoch,
    #[serde(default)]
    pub ended_at: Option<Epoch>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    pub exit_reason: ExitReason,
    #[serde(default)]
    pub consecutive_failures: u32,
    #[serde(default)]
    pub observed_at: Epoch,
}

/// One open stop (design §8). The coordinator sets `risk_class`; the daemon's
/// policy re-derives a floor from `kind` as a safety net.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stop {
    pub id: String,
    pub kind: String,
    pub risk_class: RiskClass,
    #[serde(default)]
    pub question: String,
    /// The choices offered alongside `question`, in the order they were listed.
    /// Empty for an open-ended ask; renderers show them numbered when present.
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub context_ref: Option<String>,
    #[serde(default = "default_stop_status")]
    pub status: String,
    /// DISPLAY-ONLY, and the one field here that no writer of a file sets: a decision that needs
    /// keys pressed IN the pane, so only an attach can settle it. Derived from the ledger's
    /// `OpenStop::requires_attach` where this projection is built, and carried on the published
    /// listing so a dashboard on another machine can refuse the same ones the local one does —
    /// the ledger it would otherwise have to read is not on that machine.
    #[serde(default)]
    pub needs_attach: bool,
}
fn default_stop_status() -> String {
    "awaiting_reply".to_string()
}

/// What a human should be shown for `s`: the agent's own words when it wrote any,
/// otherwise the product string for a kind the HARNESS synthesized.
///
/// Lives here, next to [`Stop`], because EVERY surface that shows a stop to a human has
/// to agree: the pmtui `Stops` block, its answer overlay, and — the one that was missed —
/// `escalation::Escalation::for_stops`, which is the desktop notification the human
/// actually receives. That one rendered a bare `kind`, so a synthesized park notified
/// somebody with the body `[stop-…] confirm_done` and nothing else.
pub fn stop_product_text(s: &Stop) -> &str {
    let question = s.question.trim();
    if !question.is_empty() {
        return question;
    }
    synthesized_stop_text(&s.kind).unwrap_or("")
}

/// The product string for a stop the HARNESS synthesized, which by definition carries no draft
/// text. `None` for every kind the harness never synthesizes: a text-less `publish` means the
/// AGENT dropped its question, and no fixed sentence can say what would be published.
///
/// **Every one is <= 74 characters, a hard constraint, not a style note.** The pmtui `Stops` block
/// truncates a row's TAIL to the pane width, and the measured budget at 120 columns is 74 — a
/// longer sentence loses its ACTION half. Any key named here must be a real Normal-mode binding.
pub fn synthesized_stop_text(kind: &str) -> Option<&'static str> {
    match kind {
        // The Confirming park (`phase_engine`), and any `confirm_done` marker whose
        // one-line summary went missing: the goal LOOKS satisfied, and the harness will
        // not close the session on the agent's word alone.
        "confirm_done" => {
            Some("Agent says the goal is met and stopped. Close it, or say keep going.")
        }
        // Always-`Hard`, and always "the harness will not decide this one": a blocking
        // in-pane dialog, or a supervisor that declined (`job_engine::park_dialog` /
        // `park_advice_refusal`). Those two DO carry the real question — this string is for
        // a `capability` stop that reaches us without one.
        "capability" => Some("Needs your decision — the harness won't make it. Enter to look."),
        // The no-progress dead end. "to retry" is literal, not encouragement:
        // `phase_engine::on_escalated` re-dispatches the SAME phase once the stop is
        // answered, feeding the answer to the worker as its `extra`. Names no key, because
        // `a` is refused on an AgentLoop+Standard row and `d` on an `Auto` row.
        "stuck" => Some("No progress after repeated tries. Answer with a direction to retry."),
        _ => None,
    }
}

/// One entry in the answer inbox (`answers.json`), appended by the daemon when
/// the human resolves an escalation (or when the safety-net auto-flows), and
/// read by the next step. `answered_by == "auto_flow"` marks a machine decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub stop_id: String,
    pub answer: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default = "default_answered_by")]
    pub answered_by: String,
    pub answered_at: Epoch,
}
fn default_answered_by() -> String {
    "user".to_string()
}

/// `session.json` — a `pmtui`-owned record of the interactive `claude`/`codex`
/// session it launched for a project, so the row can show it and `Enter` can
/// re-find it to attach. Liveness is confirmed against tmux, not this file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    /// The private tmux server socket the session lives on (`tmux -L <socket>`).
    pub socket: String,
    /// The tmux session name to attach to.
    pub tmux_session: String,
    /// Which CLI was launched (`claude` / `codex`), for display.
    pub engine: String,
    pub started_at: Epoch,
}

/// Persist the daemon's driver record.
pub fn write_driver(paths: &ProjectPaths, driver: &DriverState) -> Result<()> {
    write_json_atomic(&paths.driver(), driver)
}

/// Retention window for consumed human answers in `answers.json`. An answer older than
/// this (relative to the newest answer) is DEAD: `JobScheduler::on_blocked` only ever
/// matches answers whose `answered_at >=` the CURRENT park's `since`, and every future
/// park's `since` only increases — so an answer this old can never be delivered again.
/// Pruning them on append is what keeps `answers.json` from growing unboundedly over a
/// long-lived session (it is otherwise append-only and re-parsed every sweep).
pub const ANSWERS_RETENTION_S: Epoch = 14 * 24 * 60 * 60; // 14 days
/// Hard backstop on the answer count regardless of age — bounds a burst of answers that
/// all land inside the retention window.
pub const ANSWERS_MAX: usize = 500;

/// Drop stale answers in place: anything older than [`ANSWERS_RETENTION_S`] before the
/// newest entry, then (as a backstop) the oldest beyond [`ANSWERS_MAX`]. Answers are
/// appended in time order, so `drain(0..)` sheds the oldest; the newest are always kept.
pub(super) fn prune_answers(answers: &mut Vec<Answer>) {
    // Reference "now" is the newest answer (max, to be robust to any clock skew), not the
    // wall clock — this function is pure and needs no `Clock`.
    let Some(newest) = answers.iter().map(|a| a.answered_at).max() else {
        return;
    };
    let cutoff = newest - ANSWERS_RETENTION_S;
    answers.retain(|a| a.answered_at >= cutoff);
    if answers.len() > ANSWERS_MAX {
        let drop = answers.len() - ANSWERS_MAX;
        answers.drain(0..drop);
    }
}

/// Append an answer to the inbox, under the inbox's own write lease.
///
/// Also PRUNES stale answers (see [`prune_answers`]) so the file stays bounded.
///
/// pmtui owns `answers.json` and pmd only reads it, but "one pmtui" is a dashboard, not a
/// PROCESS: a dashboard delegates a verb to another host's own `pmtui session`, so that host now
/// has two writers of this file. Two of them loading the same bytes loses the earlier answer
/// silently, which is a human's typed prose gone with nothing on screen to say so — the lost
/// update [`crate::registry::Registry::update`] exists to prevent, on a file that matters as much.
pub fn append_answer(paths: &ProjectPaths, answer: &Answer) -> Result<()> {
    try_append_answer(paths, answer).map_err(anyhow::Error::from)
}

/// [`append_answer`] with the failure kept as a TYPE, for a caller that maps it to an exit code:
/// contention is retryable (the 3 family), an unreadable inbox never is.
pub fn try_append_answer(
    paths: &ProjectPaths,
    answer: &Answer,
) -> std::result::Result<(), crate::registry::UpdateError> {
    use crate::registry::{UpdateError, WRITE_LOCK_DELAY, WRITE_LOCK_TRIES};

    let path = paths.answers();
    let lock = crate::lease::write_lock_path(&path);
    // An UNLOCKABLE path proceeds unlocked, the same bargain the registry strikes: a read-only
    // state directory must not make a human's answer undeliverable.
    let _lease = match crate::lease::acquire_with_retry(&lock, WRITE_LOCK_TRIES, WRITE_LOCK_DELAY) {
        Ok(Some(lease)) => Some(lease),
        Ok(None) => {
            return Err(UpdateError::Contended {
                path,
                waited_ms: u128::from(WRITE_LOCK_TRIES) * WRITE_LOCK_DELAY.as_millis(),
            });
        }
        Err(_) => None,
    };
    let mut answers: Vec<Answer> =
        read_json_or(&path, Vec::new()).map_err(UpdateError::Unreadable)?;
    answers.push(answer.clone());
    prune_answers(&mut answers);
    write_json_atomic(&path, &answers).map_err(UpdateError::Unreadable)
}
