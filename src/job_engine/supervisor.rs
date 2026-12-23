//! The supervisor consult: obtain an independent verdict for one decision typed policy found
//! eligible, then reap and apply it on a later sweep. Spawning and reaping are one unit
//! because the consult is DETACHED — the tick that asks can never be the tick that hears back,
//! so the record tying them together (nonce, option list, deadline) may only be touched here.

use std::path::Path;

use anyhow::Result;

use crate::advise::{self, Consult, Refusal};
use crate::clock::Epoch;
use crate::job::{self, AgentLoopState, AutopilotEventKind, JobRun};
use crate::tmux::{self, Driver};
use crate::worker;

use super::nudge::append_context;
use super::session::mint_uuid_v4;
use super::{JobScheduler, JobTick};

/// Reap a consult's pane, and SAY SO when tmux could not confirm the kill.
///
/// NONE OF THE CALLERS ACTS ON THE KILL, which is why `Unconfirmed` is nonblocking at all four.
/// Each already holds its own evidence — a passed deadline, an `Orphaned` observation, an
/// unreadable done-signal, or an exit code read from the signal — and terminates as cleanup AFTER
/// it. So `Killed::Unconfirmed` cannot make a recorded outcome false, the way it could where the
/// kill IS the claim (`docs/decisions.md`: "a kill on a stranger is not a kill", "a discard that
/// proved nothing keeps the row"). A genuine `Err` still gates all four, and a REPLACEMENT NAMESAKE
/// can still be killed by any of them — that is substitution, which `Killed` does not rule out.
///
/// NOR IS IT EXEMPT FROM THE STREAK. `advice_failed` is this session's consult-delivery circuit
/// breaker, and a transport fault is exactly what it exists to count. A kill can also fail AFTER a
/// genuine no-result or after a successful exit, and nothing here can tell those apart, so an
/// exemption would suppress real failures. (`pmtui-codex` ran both cases.)
///
/// What `Unconfirmed` does cost is a leaked `pmsup-*` pane with nothing to attribute the stray
/// session to. The consult's own shell `timeout` and the `OWNED_PREFIXES` sweep bound that on a
/// REACHABLE socket and promise nothing about an unreachable one, so this line is the breadcrumb.
/// It stays TERSE on purpose: logging precedes persistence, and a dialog input-lock retry can
/// re-park and log the same session again, so the line must not describe what the tick recorded.
/// → `docs/decisions.md`, "a consult's reap is cleanup, not evidence".
fn reap_consult(driver: &dyn Driver, session: &str) -> Result<()> {
    if let tmux::Killed::Unconfirmed { detail } = driver.terminate(session)? {
        eprintln!("pmd: consult session {session} may be leaked — kill unconfirmed ({detail})");
    }
    Ok(())
}

/// Env kill switch for the supervisor (m20, Rule 8). An env var rather than a config
/// field on purpose: it needs no ledger-schema migration and no serde change. Parsed by
/// [`advise::supervisor_enabled`], which defaults it ON.
pub(super) const SUPERVISOR_ENV: &str = "PM_SUPERVISOR";
/// The harness's OWN reap deadline, enforced independently of `tmux::observe`. Both bounds are
/// needed: the shell `timeout` ([`SUPERVISOR_SHELL_TIMEOUT_S`]) lives inside the consult's
/// process tree and dies with it, so a consult whose session vanished, whose wrapper never ran,
/// or whose done-signal was never written still has to resolve (a headless `claude -p` was
/// measured hanging 180s). The session is PARKED while a consult is in flight, so a longer
/// deadline is a longer park — cheaper than waking a human. Raised from 90s once the
/// supervisor got tools, because a consult that reads files takes several turns.
pub(super) const SUPERVISOR_TIMEOUT_S: i64 = 210;
/// The shell-level bound (`timeout -k <grace> <secs>`), set deliberately BELOW
/// [`SUPERVISOR_TIMEOUT_S`] so an overrunning consult is normally killed by the shell and
/// observed as an honest non-zero exit (which feeds the latch streak), rather than
/// reaching the harness deadline as an unexplained "no result".
pub(super) const SUPERVISOR_SHELL_TIMEOUT_S: u64 = 180;
/// `timeout`'s SIGKILL grace after its SIGTERM.
pub(super) const SUPERVISOR_KILL_GRACE_S: u64 = 5;
/// How soon to re-check an IN-FLIGHT consult. Short, because the whole point is that the
/// worker's answer arrives on a later sweep rather than blocking this one; the cost is
/// one `has-session` (plus one `stat`) per interval for as long as a consult is running,
/// which is bounded by [`SUPERVISOR_TIMEOUT_S`].
pub(super) const SUPERVISOR_POLL_S: i64 = 2;

/// A supervisor consult the harness spawned and has not yet reaped. The reply-validation state
/// (nonce, option list, handle) is in MEMORY, because losing it is what makes a late reply
/// unreachable by construction and [`advise::validate`] cannot pass without it. The FACT that
/// the harness owes the worker an answer is DURABLE — see `parked`.
pub(super) struct AdviseInFlight {
    /// The detached `pmsup-` session + its done-signal + its tee'd log.
    pub(super) handle: tmux::StepHandle,
    /// What we asked. Keeping the whole [`Consult`] is what lets the reply be validated
    /// against the SAME nonce and the SAME option list it was built from.
    pub(super) consult: Consult,
    /// Where a validated verdict is delivered. Marker advice becomes prose on the
    /// next nudge; dialog advice becomes raw navigation keys after a locked recheck.
    pub(super) target: AdviceTarget,
    /// The harness-side reap deadline ([`SUPERVISOR_TIMEOUT_S`] past the spawn), frozen
    /// once while a human is attached — see `frozen`.
    pub(super) deadline: Epoch,
    /// Whether this consult has already spent its ONE deadline freeze.
    ///
    /// `drive`'s human-present gate returns before `advise_step`, so while a client is attached
    /// a consult is neither polled nor reaped and the detach tick would reap a supervisor that
    /// answered in ~0s as "no result" — which also counts toward `SUPERVISOR_DEAD_AFTER`, so
    /// three routine attaches used to latch the feature off with nothing said to the user. The
    /// freeze is granted AT MOST ONCE rather than sliding: the same gate precedes the marker
    /// disposer, so a human who hand-answers in the pane produces no bump, nothing abandons the
    /// consult, and an unbounded freeze would eventually type an arbitrarily STALE verdict
    /// naming an action they already took. One grant bounds staleness at 2x the timeout, past
    /// which the consult is escalated carrying the worker's real question — never dropped.
    pub(super) frozen: bool,
    /// The DURABLE half: what a restarted daemon needs to honour this consult's debt.
    /// Stamped onto every ledger write by [`JobScheduler::save_ledger`], so it can never
    /// drift from this in-memory record.
    pub(super) parked: job::ParkedAdvice,
    /// Where the reap reads this consult's verdict FROM. `None` ⇒ the claude path: read the
    /// tee'd `handle.log` (a `--output-format json` envelope). `Some(path)` ⇒ the codex path:
    /// read `codex exec --output-last-message <path>`, which holds ONLY the final message, so no
    /// log-scraping. Engine-agnostic at the reap: it just reads this path if set, else the log.
    pub(super) verdict_path: Option<std::path::PathBuf>,
}

#[derive(Debug)]
pub(super) enum AdviceTarget {
    Marker {
        stop_ids: Vec<String>,
        report_seq: u64,
        /// The SEMANTIC identity of the decision being consulted — `StopDraft::decision_fingerprint`
        /// (options, context, kind, risk, effect), captured here because `advice_refused` needs to
        /// know whether a second refusal is about the SAME decision and the draft is gone by then.
        /// Not `stop_ids`: those change on every report, so a verbatim re-ask after "keep going"
        /// would read as a new decision and never accumulate — which is the one case the refusal cap
        /// exists for. → `docs/decisions.md`, "three right refusals are not a broken decider".
        decision_fingerprint: u64,
    },
    Dialog {
        dialog: tmux::PaneDialog,
        /// Consult option index -> desired original pane-option set. Single
        /// choices map to one index; bounded multi-select combinations map to
        /// multiple. Meta choices remain only in the stale-pane snapshot.
        option_sets: Vec<Vec<usize>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AbandonedAdvice {
    pub(super) decider_seq: u64,
    pub(super) report_seq: Option<u64>,
}

/// What [`JobScheduler::advise_step`] decided about an in-flight consult.
pub(super) enum AdviseStep {
    /// No consult in flight — carry on with the tick unchanged.
    NotEngaged,
    /// A consult is still running (or was just reaped into an escalation): return this
    /// tick as-is and do NOT nudge.
    Yields(JobTick),
    /// A verdict was validated and written to `pending_context`: reload the ledger and
    /// carry on, so the ordinary idle-gated nudge delivers it.
    Applied,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum AdviceSpawn {
    Spawned(JobTick),
    Empty,
    Unavailable,
    Unconsultable,
}

#[derive(Clone, Copy)]
pub(super) struct DeciderSelection<'a> {
    pub(super) engine: crate::registry::Engine,
    pub(super) model: Option<&'a str>,
    pub(super) reported_kind: Option<crate::pmstate::StopKind>,
    pub(super) effect: Option<crate::worker::StopEffect>,
    pub(super) policy: job::DeciderPolicy,
}

pub(super) struct DeciderSkip<'a> {
    pub(super) engine: crate::registry::Engine,
    pub(super) model: Option<&'a str>,
    pub(super) target: job::DeciderTarget,
    pub(super) question: &'a str,
    pub(super) options: &'a [String],
    pub(super) policy: job::DeciderPolicy,
    pub(super) reason: String,
    pub(super) reported_kind: Option<crate::pmstate::StopKind>,
    pub(super) effect: Option<crate::worker::StopEffect>,
}

impl JobScheduler {
    pub(super) fn cleanup_completed_advice_artifacts(&self, state: &AgentLoopState) {
        let active = state.advice_inflight.as_ref().map(|parked| parked.seq);
        let mut cleaned_through = self.advice_cleanup_seq.get();
        for run in &state.decider_runs {
            if run.finished_at.is_some() && run.seq > cleaned_through && Some(run.seq) != active {
                if !self.cleanup_advice_artifacts(run.seq) {
                    break;
                }
                cleaned_through = cleaned_through.max(run.seq);
            }
        }
        self.advice_cleanup_seq.set(cleaned_through);
    }

    pub(super) fn cleanup_advice_artifacts(&self, seq: u64) -> bool {
        if std::fs::symlink_metadata(self.paths.steps_dir())
            .is_ok_and(|metadata| metadata.file_type().is_symlink())
        {
            eprintln!(
                "refusing to clean decider artifacts through symlinked steps directory {}",
                self.paths.steps_dir().display()
            );
            return false;
        }
        let session = tmux::supervisor_session_name(&self.project_id, &self.work_dir, seq);
        let done = self.paths.advice_done_signal(seq);
        let mut cleanup_succeeded = true;
        for path in [
            done.clone(),
            path_with_suffix(&done, ".code"),
            path_with_suffix(&done, ".tmp"),
            self.paths.advice_log(seq),
            self.paths.advice_last_message(seq),
            self.paths.steps_dir().join(format!("{session}.run.sh")),
        ] {
            cleanup_succeeded &= remove_advice_artifact(&path);
        }
        cleanup_succeeded && remove_empty_steps_dir(&self.paths.steps_dir())
    }

    pub(super) fn next_decider_seq(&mut self) -> u64 {
        self.advise_seq = self.advise_seq.saturating_add(1);
        self.advise_seq
    }

    pub(super) fn record_decider_skip(
        &mut self,
        state: &mut AgentLoopState,
        now: Epoch,
        skip: DeciderSkip<'_>,
    ) {
        state.record_decider_run(job::DeciderRun {
            seq: self.next_decider_seq(),
            started_at: now,
            finished_at: Some(now),
            engine: skip.engine,
            model: skip.model.map(str::to_string),
            target: skip.target,
            question: skip.question.to_string(),
            options: skip.options.to_vec(),
            reported_kind: skip.reported_kind,
            effect: skip.effect,
            policy: skip.policy,
            outcome: job::DeciderOutcome::Skipped {
                reason: skip.reason,
                reported_kind: skip.reported_kind,
                effect: skip.effect,
            },
        });
    }

    /// Abandon any in-flight consult, killing its `pmsup-` session so none is leaked. Its reply
    /// becomes unreachable by construction: the [`AdviseInFlight`] holding the nonce and option
    /// list is gone, so there is nothing to validate a late answer AGAINST. Called wherever the
    /// question stops being the live one — a fresh marker bump, a human answer, a relaunch.
    ///
    /// Also drops an INHERITED debt, and because [`JobScheduler::save_ledger`] stamps
    /// `advice_inflight` from these two fields, this is the ONE place that has to know a consult
    /// stopped mattering. `on_blocked` calls it BEFORE appending the human's answer to
    /// `pending_context`, so a "no, don't do that" is never delivered with an approval attached.
    pub(super) fn abandon_advice(
        &mut self,
        driver: &dyn Driver,
        ledger: &AgentLoopState,
    ) -> Result<Option<AbandonedAdvice>> {
        let abandoned = if let Some(inflight) = self.advise.as_ref() {
            let report_seq = match &inflight.target {
                AdviceTarget::Marker { report_seq, .. } => Some(*report_seq),
                AdviceTarget::Dialog { .. } => None,
            };
            Some(AbandonedAdvice {
                decider_seq: inflight.parked.seq,
                report_seq,
            })
        } else {
            self.advise_orphaned.as_ref().map(|parked| {
                let report_seq = ledger
                    .advice_queue
                    .iter()
                    .find(|queued| parked.stop_ids.contains(&queued.stop_id))
                    .map(|queued| queued.report_seq);
                AbandonedAdvice {
                    decider_seq: parked.seq,
                    report_seq,
                }
            })
        };
        if let Some(inflight) = self.advise.as_ref() {
            driver.terminate(&inflight.handle.session)?;
        } else if let Some(parked) = self.advise_orphaned.as_ref() {
            let session =
                tmux::supervisor_session_name(&self.project_id, &self.work_dir, parked.seq);
            driver.terminate(&session)?;
        }
        self.advise = None;
        self.advise_orphaned = None;
        Ok(abandoned)
    }

    /// Start ONE consult about the first auto-flow stop and park a short recheck, so this tick
    /// wins and no nudge is typed while the harness has nothing to say. Siblings stay in the
    /// durable queue and get their own independently validated verdict on later sweeps.
    ///
    /// [`AdviceSpawn`] separates session-wide unavailability from one malformed or oversized
    /// decision, so a bad current item cannot force valid queued siblings to the human.
    ///
    /// Deliberately does NOT call [`JobScheduler::ensure_session`]: that is the WORKER's
    /// lifecycle, and it would mint or resume the worker's `conversation_id`, breaking
    /// one-conversation-one-writer. A blocking wait would freeze every other session's sweep.
    pub(super) fn spawn_advice(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        next: &AgentLoopState,
        auto: &[(String, crate::worker::StopDraft)],
        decider_engine: crate::registry::Engine,
        decider_model: Option<&str>,
    ) -> Result<AdviceSpawn> {
        // A LATCHED DECIDER EARNS ONE PROBE once `SUPERVISOR_LATCH_COOLDOWN_S` has passed, so a row
        // latched by a transient fault is not latched for its life. The probe is an ORDINARY consult
        // — same grant, floor and nonce checks — and a failure re-latches with a fresh clock, so a
        // permanently broken transport costs one consult an hour rather than one per decision. Only
        // a usable verdict turns the decider back on, through `note_success`.
        // → `docs/decisions.md`, "a latched decider earns one probe, not a reprieve".
        self.advise_health.adopt_legacy_latch(now);
        let probing = self.advise_health.latched && self.advise_health.probe_is_due(now);
        if !self.advise_enabled || (self.advise_health.latched && !probing) {
            return Ok(AdviceSpawn::Unavailable);
        }
        let Some((first_id, first)) = auto.first() else {
            return Ok(AdviceSpawn::Empty);
        };
        let consult = Consult {
            nonce: mint_uuid_v4(),
            // The same `brief.md` the nudge quotes; unreadable reads as empty rather than
            // erroring, and the supervisor then refuses, which is the right answer. CLAMPED
            // because `brief.md` is unbounded human input riding into every consult of the
            // session: a design doc pasted there crowds out the question it must answer, and an
            // uncounted goal surfaces as three escalations and a latch rather than "too big".
            goal: advise::clamp_goal(
                &std::fs::read_to_string(self.paths.brief()).unwrap_or_default(),
            ),
            question: first.question.clone(),
            options: first.options.clone(),
            reported_effect: Some(first.effect.summary()),
            // Milestone C: fresh, in-memory recent-history projection (newest-first, current
            // decision excluded, coherent open-stops, clamped). Empty ⇒ the prompt omits the
            // SITUATION fence and this consult runs on goal+question exactly as before.
            situation: project_situation(next),
            // A standing human directive, read fresh like the goal. Missing/unreadable ⇒
            // empty ⇒ no DIRECTIVE fence (consult runs on goal+question as before). CLAMPED
            // on its own budget (excluded from is_consultable), TRUSTED+restrictive framing
            // lives in build_consult_prompt.
            directive: advise::clamp_directive(
                &std::fs::read_to_string(self.paths.directive()).unwrap_or_default(),
            ),
        };
        let target = AdviceTarget::Marker {
            decision_fingerprint: first.decision_fingerprint(),
            stop_ids: vec![first_id.clone()],
            report_seq: next.report_generation,
        };
        let policy = job::DeciderPolicy {
            kind: first.kind,
            labelled_risk: first.risk_class,
            effective_risk: crate::policy::effective_risk_kind(first.kind, first.risk_class),
        };
        let decider_bin = decider_engine.bin();
        if !self.supervisor_binary_present(decider_bin, self.advise_health.latched) {
            self.advise_health.latch_off(
                &self.project_id,
                &format!("`{decider_bin}` is not on PATH, so no consult can run"),
                now,
            );
            return Ok(AdviceSpawn::Unavailable);
        }
        if !consult.is_consultable() {
            return Ok(AdviceSpawn::Unconsultable);
        }
        Ok(
            match self.spawn_consult(
                driver,
                now,
                next,
                consult,
                target,
                DeciderSelection {
                    engine: decider_engine,
                    model: decider_model,
                    reported_kind: Some(first.kind),
                    effect: Some(first.effect),
                    policy,
                },
            )? {
                Some(tick) => AdviceSpawn::Spawned(tick),
                None => AdviceSpawn::Unavailable,
            },
        )
    }

    pub(super) fn spawn_consult(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        next: &AgentLoopState,
        consult: Consult,
        target: AdviceTarget,
        decider: DeciderSelection<'_>,
    ) -> Result<Option<JobTick>> {
        let DeciderSelection {
            engine: decider_engine,
            model: decider_model,
            reported_kind,
            effect,
            policy,
        } = decider;
        // A missing binary does not fail `spawn_step`: its shell exits 127 later.
        // Probe first so a missing binary reaches the human without paying for a doomed consult.
        let decider_bin = decider_engine.bin();
        // A PROBE RE-CHECKS THE BINARY, because the cache holds negatives for the life of the
        // process and the repair it is probing for may be exactly that.
        let probing = self.advise_health.latched;
        if !self.supervisor_binary_present(decider_bin, probing) {
            self.advise_health.latch_off(
                &self.project_id,
                &format!("`{decider_bin}` is not on PATH, so no consult can run"),
                now,
            );
            return Ok(None);
        }
        if !consult.is_consultable() {
            return Ok(None);
        }
        // SPEND THE PROBE HERE, and nowhere earlier. Both sources — the marker path and the pane
        // dialog path — converge on this function, so one reservation covers both; an earlier stamp
        // in `spawn_advice` stranded a dialog-only row, which `pmtui-codex` measured. It is also
        // AFTER consultability and the binary check, because stamping before them spent the hour on
        // a consult that never launched: an oversized marker advanced the durable stamp with ZERO
        // spawns, so a valid sibling lost its probe. Also measured.
        // → `docs/decisions.md`, "a latched decider earns one probe, not a reprieve".
        if probing {
            self.advise_health.latched_at = Some(now);
        }
        let seq = self.next_decider_seq();
        let session = tmux::supervisor_session_name(&self.project_id, &self.work_dir, seq);
        // Milestone E: the decider skill is APPENDED to the consult's `--system-prompt` because the
        // consult runs `--bare` (which disables skill auto-discovery, so a file-based skill cannot
        // reach it). The `SUPERVISOR_SYSTEM_PROMPT` const now carries a conditional DIRECTIVE
        // paragraph (added for the human-directive channel), but C's supervisor tests assert its
        // exact SUBSTRINGS via `.contains()`, so those still hold; the decider body is purely
        // additive after it.
        let system_prompt = format!(
            "{}\n\n{}",
            advise::SUPERVISOR_SYSTEM_PROMPT,
            crate::skills::DECIDER_SKILL_MD
        );
        // Dispatch on the SELECTED engine. The claude arm is byte-for-byte the pre-switch path
        // (model pin + `--json-schema` + opt-in budget, verdict read from the tee'd log); the
        // codex arm builds `codex exec … --output-last-message <path>` and points the reap at that
        // isolated file. `advise::validate` re-derives every guarantee from whatever the engine
        // emits, so a non-verdict reply on either arm escalates rather than being trusted.
        let (argv, verdict_path, resolved_model) = match decider_engine {
            crate::registry::Engine::Claude => {
                // The pinned model is overridable because WHICH id resolves is deployment
                // specific, and a wrong one fails SILENTLY (see `build_supervisor_command`).
                // The per-session `config.decider_model` wins when set; otherwise the existing
                // env→const fallback is used byte-for-byte (backward-compat: the decider
                // benchmark relies on the unset behaviour). An empty/whitespace override reads
                // as unset (filtered here, exactly like the env branch below does its own).
                let model = decider_model
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        std::env::var(worker::SUPERVISOR_MODEL_ENV)
                            .ok()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| worker::SUPERVISOR_MODEL.to_string())
                    });
                let argv = worker::build_supervisor_command(
                    &model,
                    &system_prompt,
                    advise::OUTPUT_SCHEMA,
                    &advise::build_consult_prompt(&consult),
                    SUPERVISOR_SHELL_TIMEOUT_S,
                    SUPERVISOR_KILL_GRACE_S,
                    // Unset => no cap, deliberately. Read here rather than inside
                    // `build_supervisor_command` so that function stays pure over its arguments,
                    // exactly as the model override already is.
                    std::env::var(worker::SUPERVISOR_BUDGET_USD_ENV)
                        .ok()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .as_deref(),
                );
                (argv, None, Some(model))
            }
            crate::registry::Engine::Codex => {
                // Opt-in model pin (codex resolves a default itself); no `--json-schema`/budget.
                // The per-session `config.decider_model` wins when set; otherwise the existing
                // env→`None` fallback. `None`/empty ⇒ no `-m`, exactly as the builder documents:
                // an empty/whitespace override is filtered here so it behaves identically to `None`.
                let model = decider_model
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string)
                    .or_else(|| {
                        std::env::var(worker::SUPERVISOR_CODEX_MODEL_ENV)
                            .ok()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                    });
                let last = self.paths.advice_last_message(seq);
                let argv = worker::build_supervisor_command_codex(
                    model.as_deref(),
                    &system_prompt,
                    &advise::build_consult_prompt(&consult),
                    &last.to_string_lossy(),
                    SUPERVISOR_SHELL_TIMEOUT_S,
                    SUPERVISOR_KILL_GRACE_S,
                );
                (argv, Some(last), model)
            }
        };
        let audit = job::DeciderRun {
            seq,
            started_at: now,
            finished_at: None,
            engine: decider_engine,
            model: resolved_model,
            target: match &target {
                AdviceTarget::Marker { .. } => job::DeciderTarget::Marker,
                AdviceTarget::Dialog { .. } => job::DeciderTarget::Dialog,
            },
            // A PERSON reads this as "Asked": the dialog's display text, not the consult's, which
            // carries every row the floor reads (a tool heading included).
            question: match &target {
                AdviceTarget::Dialog { dialog, .. } => dialog.display_question(),
                AdviceTarget::Marker { .. } => consult.question.clone(),
            },
            options: consult.options.clone(),
            reported_kind,
            effect,
            policy,
            outcome: job::DeciderOutcome::Consulting,
        };
        let done = self.paths.advice_done_signal(seq);
        let log = self.paths.advice_log(seq);
        // Clear files a PREVIOUS consult left at these paths: the seq counter is unique only
        // within one daemon process, and a restart AFTER one finished leaves no record to resume
        // from, so the counter returns to 0 and this consult inherits a completed one's
        // done-signal and log. `tmux::observe` reads the done-signal before the wrapper writes
        // anything, so the next sweep would reap the dead consult's exit code as this one's —
        // the nonce would refuse the stale REPLY, but at the cost of a spurious `Capability`
        // escalation and a step toward the refusal latch.
        let _ = std::fs::remove_file(&done);
        let _ = std::fs::remove_file(&log);
        // Same reason for the codex verdict file: a restart after a prior consult FINISHED
        // returns the seq counter to 0, so this consult could inherit a completed one's
        // `advice-<seq>.last` and reap a stale verdict. Removing it first makes that moot.
        if let Some(vp) = &verdict_path {
            let _ = std::fs::remove_file(vp);
        }
        let until = now + SUPERVISOR_POLL_S;
        let parked_record = job::ParkedAdvice {
            seq,
            stop_ids: match &target {
                AdviceTarget::Marker { stop_ids, .. } => stop_ids.clone(),
                AdviceTarget::Dialog { .. } => Vec::new(),
            },
            pane_dialog: matches!(&target, AdviceTarget::Dialog { .. }),
        };
        // Persist ownership BEFORE spawning. A daemon crash after the tmux session starts can then
        // reconstruct its deterministic name, terminate it, and close the audit instead of leaking
        // an unowned decider process.
        self.advise_orphaned = Some(parked_record.clone());
        let mut parked = next.clone();
        parked.record_decider_run(audit.clone());
        parked.run = JobRun::Monitoring { until };
        parked.updated_at = now;
        self.save_ledger(&mut parked)?;

        let handle = match driver.spawn_step(&session, &self.work_dir, &argv, &done, &log) {
            Ok(h) => h,
            Err(e) => {
                // Rule 6: a spawn failure is a real fault, so it is surfaced ONCE to the
                // human rather than papered over — and it latches the feature off
                // immediately, so the next eligible report escalates without another spawn. Same
                // split as
                // `ProgramNotifier`: a spawn error has nothing transient about it.
                self.advise_health.latch_off(
                    &self.project_id,
                    &format!("a consult could not be spawned ({e})"),
                    now,
                );
                let refusal = Refusal::NoResult {
                    detail: format!("the consult could not be started ({e})"),
                };
                self.advise_orphaned = None;
                let mut audited = parked;
                audited.finish_decider_run(
                    seq,
                    now,
                    job::DeciderOutcome::Failed {
                        reason: refusal.to_string(),
                    },
                );
                return self
                    .park_advice_refusal(now, &audited, &consult, &target, &refusal)
                    .map(Some);
            }
        };
        // Park a SHORT recheck (not the cadence): the answer is worth waiting a couple of
        // seconds for, and this tick must not nudge. Nothing is consumed — no wake, no
        // `pending_context`, no answer — so this is the same shape as a busy re-park. The
        // marker bookkeeping in `next` (`last_marker_seq`, `last_status`, `continuations`)
        // IS persisted, so the same bump is never disposed twice.
        self.advise_orphaned = None;
        self.advise = Some(Box::new(AdviseInFlight {
            handle,
            consult,
            deadline: now + SUPERVISOR_TIMEOUT_S,
            frozen: false,
            parked: parked_record,
            target,
            verdict_path,
        }));
        self.run = JobRun::Monitoring { until };
        Ok(Some(JobTick::Monitoring { until }))
    }

    /// Whether the supervisor's binary is on `PATH`, probed at most once per session and
    /// cached (a `PATH` scan per auto-flow report would be silly, and pmd's env is fixed at
    /// launch anyway).
    ///
    /// Fails SAFE toward "present": an unreadable `PATH` leaves the behaviour exactly as it
    /// was before this probe existed (spawn, and let the exit code speak), because refusing
    /// to consult on the strength of a failed probe would disable a working supervisor.
    /// Whether the decider binary is on PATH. Cached, EXCEPT when a latched row is spending its
    /// probe.
    ///
    /// `get_or_insert_with` caches a NEGATIVE answer for the life of the process, so a repaired
    /// installation was never seen: `pmtui-codex` installed the missing executable and measured a
    /// fresh PATH check answering `true` while the same scheduler still answered `false`. A probe
    /// that cannot see the repair just re-latches every hour without trying it, which defeats the
    /// whole recovery. A fresh check costs one `PATH` walk, once an hour at most.
    /// → `docs/decisions.md`, "a latched decider earns one probe, not a reprieve".
    pub(super) fn supervisor_binary_present(&mut self, bin: &str, fresh: bool) -> bool {
        // THE PIN REPLACES THE PATH WALK, NOT THE CACHING. See `advise_binary_pinned`. Placing it
        // ahead of both branches instead made the cache path dead whenever a fixture pinned, which
        // is every fixture — the gate caught that as a coverage drop on this file, and it was a
        // design error before it was a coverage one: the pin stands in for the ENVIRONMENT, and
        // whether an answer is cached or re-read is this method's own logic, which tests must still
        // cover.
        let pinned = self.advise_binary_pinned;
        let probe = move |bin: &str| pinned.unwrap_or_else(|| binary_on_path(bin));
        if fresh {
            let present = probe(bin);
            self.advise_binary = Some(present);
            return present;
        }
        *self.advise_binary.get_or_insert_with(|| probe(bin))
    }

    /// Resolve an in-flight consult, if there is one. Runs on every driven tick, between the
    /// marker disposer and the pane classifier — see the call site in [`JobScheduler::drive`]
    /// for why that ordering is the safe one. Every path out either yields a tick (so no nudge
    /// is typed) or reports `Applied` after writing the answer to `pending_context`; nothing
    /// here types anything, so the budget and consumption invariants stay in `nudge`. A human
    /// attach FREEZES the deadline once — see [`AdviseInFlight::frozen`].
    pub(super) fn advise_step(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
    ) -> Result<AdviseStep> {
        let Some(inflight) = self.advise.take() else {
            // Nothing live — but this daemon may have INHERITED a debt from one that died
            // mid-consult, which only the first driven tick after a restart can pay.
            if let Some(parked) = self.advise_orphaned.take() {
                let recovered = self.recover_parked_advice(driver, now, base, &parked);
                if recovered.is_err() {
                    self.advise_orphaned = Some(parked);
                }
                return recovered;
            }
            return Ok(AdviseStep::NotEngaged);
        };
        // (1) The harness's OWN reap deadline, checked BEFORE `observe` and completely
        // independently of it. The shell `timeout` lives inside the consult's process
        // tree, so it cannot help when the tree is what went missing: a session killed
        // from outside, a wrapper that never ran, a done-signal never written. This is
        // the check that makes "no decision this tick" reachable without observing
        // anything at all.
        if now >= inflight.deadline {
            if let Err(error) = reap_consult(driver, &inflight.handle.session) {
                self.advise = Some(inflight);
                return Err(error);
            }
            if inflight.frozen {
                // The deadline was already extended once for an attached human and STILL
                // expired, so a human has owned this pane for longer than the whole freeze
                // allowance. Escalate (the worker's real question reaches them — never drop
                // it, which would consume the marker bump and deliver nothing), but say
                // something TRUE and do not count it toward `SUPERVISOR_DEAD_AFTER`: a
                // consult that could not be reaped because a human was using the terminal is
                // no evidence at all that the transport is broken, and counting it is how
                // three routine attaches used to latch the feature off in silence.
                // WHAT `frozen` ACTUALLY MEANS is that a freeze was granted ONCE, not that a
                // human held the pane for the whole allowance. `pmtui-codex` attached at +10,
                // detached at +11 and let the consult expire: the old wording then told the human
                // they had been attached for longer than 210s, which is false. The reason is also
                // kept independent of whether the kill was confirmed.
                let refusal = Refusal::NoResult {
                    detail: format!(
                        "the deadline was extended once for an attached human and still expired \
                         after {SUPERVISOR_TIMEOUT_S}s, so this decision was never collected — it \
                         is yours"
                    ),
                };
                let mut audited = base.clone();
                audited.finish_decider_run(
                    inflight.parked.seq,
                    now,
                    job::DeciderOutcome::Interrupted {
                        reason: refusal.to_string(),
                    },
                );
                return self
                    .park_advice_refusal(
                        now,
                        &audited,
                        &inflight.consult,
                        &inflight.target,
                        &refusal,
                    )
                    .map(AdviseStep::Yields);
            }
            // COLLECTED, NOT PRODUCED. The deadline check runs BEFORE `observe`, so it proves only
            // that pmd did not collect an answer in time. `pmtui-codex` wrote a valid nonce-bearing
            // verdict and exit 0 before advancing the clock past the deadline: the tick still
            // recorded this, streak 1. An answer may well exist on disk.
            let detail = format!("no answer collected within {SUPERVISOR_TIMEOUT_S}s");
            return self
                .advice_failed(now, base, &inflight, detail)
                .map(AdviseStep::Yields);
        }
        let exit = match tmux::observe(driver, &inflight.handle) {
            // `CannotObserveYet` TAKES THE SAME ARM, and that is the whole fix. Nothing this
            // launch's server said could be trusted — an unreachable socket, a replacement
            // answering, a missing identity, or a probe that could not run — so the consult is
            // re-parked exactly as if it were still thinking: no escalation, no
            // `no_result_streak`, no deadline moved, no verdict consumed. The deadline check
            // above runs BEFORE this and independently, so this arm cannot wedge a consult for
            // ever. NARROWER THAN "an expiry still escalates", which is what this comment used to
            // say: `pmtui-codex` points out :615 restores `inflight` and returns `Err` when
            // `terminate` itself errors, so persistent GENUINE termination errors can still prevent
            // the normal timeout escalation — an `Ok(Unconfirmed)` cannot. A replacement NAMESAKE
            // can also be targeted at expiry by that same unverified `terminate`. Both predate this
            // change; it only stops an unreachable socket being read as an exit.
            // → `docs/decisions.md`, "silence is not an orphan".
            Ok(tmux::Observation::Running | tmux::Observation::CannotObserveYet) => {
                // Still thinking. Come back soon and consume NOTHING (no nudge, no wake,
                // no `pending_context`, no answer) — byte-for-byte the Busy re-park's
                // shape. Deliberately does NOT touch `busy_since`: a session waiting on
                // its own supervisor is not evidence about the WORKER's progress either
                // way, so the stall backstop keeps whatever window the pane earned.
                let until = now + SUPERVISOR_POLL_S;
                self.advise = Some(inflight);
                self.persist_run(base, now, JobRun::Monitoring { until }, None)?;
                return Ok(AdviseStep::Yields(JobTick::Monitoring { until }));
            }
            Ok(tmux::Observation::Completed { exit_code }) => exit_code,
            Ok(tmux::Observation::Orphaned) => {
                if let Err(error) = reap_consult(driver, &inflight.handle.session) {
                    self.advise = Some(inflight);
                    return Err(error);
                }
                // NOT NECESSARILY DEAD. `Observation::Orphaned` also covers a present but
                // unparseable done-signal on a perfectly live session (`tmux/driver.rs`), so
                // "the session died" was a claim this arm cannot make.
                let detail = "the consult recorded no usable exit code".to_string();
                return self
                    .advice_failed(now, base, &inflight, detail)
                    .map(AdviseStep::Yields);
            }
            // A genuine I/O fault reading the done-signal. Treated as "no result" rather
            // than propagated: an unreadable signal must not poison the whole session.
            Err(e) => {
                if let Err(error) = reap_consult(driver, &inflight.handle.session) {
                    self.advise = Some(inflight);
                    return Err(error);
                }
                let detail = format!("the consult's done-signal was unreadable ({e})");
                return self
                    .advice_failed(now, base, &inflight, detail)
                    .map(AdviseStep::Yields);
            }
        };
        // Reaped either way, so the session has served its purpose: terminate it before
        // anything else, so a `remain-on-exit` corpse cannot outlive the consult.
        if let Err(error) = reap_consult(driver, &inflight.handle.session) {
            self.advise = Some(inflight);
            return Err(error);
        }
        if exit != 0 {
            let detail = format!("the consult exited {exit}");
            let tick = self.advice_failed(now, base, &inflight, detail)?;
            return Ok(AdviseStep::Yields(tick));
        }
        // Exit 0. Read the verdict from wherever this engine put it: the codex path isolates it in
        // `verdict_path` (`--output-last-message`); the claude path leaves it in the tee'd log
        // (never the pane, which is a rendering of the reply rather than the reply itself). An
        // unreadable/absent source is an empty string, which `validate` refuses as `NoJson` — no
        // `unwrap` on untrusted bytes on either path.
        let source = inflight
            .verdict_path
            .as_deref()
            .unwrap_or(&inflight.handle.log);
        let raw = std::fs::read_to_string(source).unwrap_or_default();
        let verdict = match advise::validate(&inflight.consult, &raw) {
            Ok(v) => v,
            Err(refusal) => {
                let tick = self.advice_refused(now, base, &inflight, &refusal)?;
                return Ok(AdviseStep::Yields(tick));
            }
        };
        if matches!(&inflight.target, AdviceTarget::Dialog { .. }) {
            return self.apply_dialog_verdict(driver, now, base, inflight, verdict);
        }
        let audit_outcome = decider_resolved_outcome(&verdict);
        let text = match advise::apply_text(&inflight.consult, &verdict) {
            Ok(t) => t,
            Err(refusal) => {
                let tick = self.advice_refused(now, base, &inflight, &refusal)?;
                return Ok(AdviseStep::Yields(tick));
            }
        };
        // Rule 7 — ANTI-PING-PONG. If the pane looks byte-for-byte as it did when we last
        // delivered advice AND the advice is byte-for-byte the same, the worker did not
        // act on what we already typed, so typing it again is a loop that spends tokens
        // forever and tells the human nothing. Refuse and escalate instead. One
        // `capture-pane`, and only on a reap tick (which is rare), so this adds no cost to
        // the 500ms sweep.
        let pane = driver
            .capture_tail(&self.loop_session(), 40)
            .unwrap_or_default();
        let fingerprint = (advise::text_hash(&pane), text);
        if self.advise_last.as_ref() == Some(&fingerprint) {
            return self
                .advice_refused(now, base, &inflight, &Refusal::NoProgress)
                .map(AdviseStep::Yields);
        }
        // Usable advice. It rides to the agent as `pending_context` — the ONE durable
        // carrier — so it is on DISK before anything tries to type it, and APPENDED
        // rather than assigned so an undelivered human answer parked there is not
        // destroyed (the m18 closure; see `append_context`).
        self.advise_health.note_success();
        let mut applied = base.clone();
        applied.pending_context = Some(append_context(
            applied.pending_context.take(),
            fingerprint.1.clone(),
        ));
        // Leave an AUDIT TRAIL for a decision taken in the user's name. Until now only
        // REFUSALS wrote `last_status`, which is exactly backwards: the dashboard showed
        // every time the harness declined to decide and nothing at all when it decided FOR
        // them. `last_status` is the line pmtui already renders, so this costs no new
        // surface — and the m20 sanitizers ran on `fingerprint.1` before it got here, which
        // is why quoting it is safe.
        applied.last_status = Some(format!(
            "the session supervisor resolved a low-stakes decision on your behalf: \
             {}",
            one_line(&fingerprint.1)
        ));
        applied.updated_at = now;
        if let AdviceTarget::Marker {
            stop_ids,
            report_seq,
            ..
        } = &inflight.target
        {
            applied
                .advice_queue
                .retain(|queued| !stop_ids.contains(&queued.stop_id));
            applied.record_decision(job::DecisionRecord::at(
                now,
                None,
                job::DecisionKind::AutoFlow,
                Some(inflight.consult.question.clone()),
                stop_ids.clone(),
            ));
            if applied.advice_queue.is_empty() {
                applied.finish_turn_review(*report_seq, job::TurnReviewOutcome::AutoFlow);
            }
        }
        applied.finish_decider_run(inflight.parked.seq, now, audit_outcome);
        applied.record_event(
            now,
            AutopilotEventKind::SupervisorResolved(Some(one_line(&fingerprint.1))),
        );
        self.save_ledger(&mut applied)?;
        self.advise_last = Some(fingerprint);
        Ok(AdviseStep::Applied)
    }
}

pub(super) fn path_with_suffix(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    value.into()
}

fn remove_advice_artifact(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => {
            eprintln!(
                "completed decider artifact was preserved at {}: {error}",
                path.display()
            );
            false
        }
    }
}

fn remove_empty_steps_dir(path: &Path) -> bool {
    match std::fs::remove_dir(path) {
        Ok(()) => true,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
            ) =>
        {
            true
        }
        Err(error) => {
            eprintln!(
                "empty decider artifact directory was preserved at {}: {error}",
                path.display()
            );
            false
        }
    }
}

fn decider_resolved_outcome(verdict: &crate::advise::Verdict) -> job::DeciderOutcome {
    match verdict {
        crate::advise::Verdict::Select {
            index,
            option,
            reason,
        } => job::DeciderOutcome::Resolved {
            answer: format!("option {} \u{2014} {option}", index + 1),
            reason: reason.clone(),
        },
        crate::advise::Verdict::Answer { text, reason } => job::DeciderOutcome::Resolved {
            answer: text.clone(),
            reason: reason.clone(),
        },
    }
}

/// Flatten text to one line for a `last_status` dashboard entry. The supervisor's own text
/// is already control-byte-free and length-capped by [`advise::validate`]; the harness
/// assembles it into a multi-line payload for the pane, and a status line is not the place
/// for that shape.
pub(super) fn one_line(s: &str) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 200 {
        return flat;
    }
    let cut: String = flat.chars().take(200).collect();
    format!("{cut}…")
}

/// Project the run's recent decider history into the `SITUATION` the supervisor sees. Pure over
/// `next`; NEVER persisted. Ordered NEWEST-FIRST so [`advise::clamp_situation`] keeps the recent
/// head and drops the stale tail.
///
/// Open stops are read from the LIVE [`AgentLoopState::open_stops`], never from
/// `next.situation.open_stops`, which can be stale on a non-escalate arm and empty-but-`Blocked`
/// on auto-flow. No standalone `state` line, because the report snapshot can contradict live
/// open stops. Only completed decisions are persisted, so the in-flight one is absent.
pub fn project_situation(next: &AgentLoopState) -> String {
    let mut lines: Vec<String> = Vec::new();

    // (1) The agent's own most recent intent — the freshest signal, so it heads the
    //     newest-first order and survives the clamp. (s_c1/s_c3 project last_plan.)
    if let Some(plan) = next
        .last_plan
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lines.push(format!("- the agent's stated next step: {plan}"));
    }
    if let Some(status) = next
        .situation
        .as_ref()
        .and_then(|situation| situation.status.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lines.push(format!("- the worker's latest reported result: {status}"));
    }

    // (2) An OBJECTIVE progress signal from D's counter — a fact, not precedent.
    if next.stale_plan_streak > 0 {
        lines.push(format!(
            "- objective signal: the agent has restated the same plan {}× without the marker \
             advancing",
            next.stale_plan_streak
        ));
    }

    // (3) Recent prior decisions, newest-first.
    for d in next.decisions.iter().rev() {
        if let Some(summary) = d
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            lines.push(format!(
                "- earlier this run pmd handled ({}): {summary}",
                d.kind.as_str()
            ));
        }
    }

    // (4) Stops the session is CURRENTLY blocking a human on — LIVE, authoritative.
    for s in &next.open_stops {
        lines.push(format!(
            "- still awaiting a human decision on stop {}",
            s.id
        ));
    }

    if lines.is_empty() {
        // C-5: a thin/fresh ledger projects NOTHING; the SITUATION fence is omitted and the
        // consult still runs on goal+question (never a forced static note).
        return String::new();
    }
    advise::clamp_situation(&lines.join("\n"))
}

/// Whether `name` resolves to an executable file on `PATH` — the supervisor's cheap
/// pre-flight (see [`JobScheduler::supervisor_binary_present`]).
///
/// FAIL-OPEN, and now says so: `or_unknown` reads an unreadable `PATH` as "present", so the
/// behaviour is exactly what it was before this probe existed (spawn, and let the exit code
/// speak) rather than switching a working supervisor off. The search itself lives in
/// [`crate::which`], because the tmux driver asked the same question and answered this case
/// the other way — one process, two answers.
pub(super) fn binary_on_path(name: &str) -> bool {
    crate::which::on_env_path(name).or_unknown()
}
