//! What the harness does when a consult does NOT produce a usable verdict: escalate
//! the worker's REAL question to the human, count the failure toward the latch that
//! latches the broken transport off rather than retrying forever, and handles a consult debt
//! inherited from a daemon that
//! died mid-consult. Kept apart from [`super::supervisor`] because these are the
//! paths that have to be trusted: every one of them must reach a human,
//! and none of them may leave a blanket approval behind.

use anyhow::{Context, Result, bail};

use crate::advise::{Consult, Refusal};
use crate::clock::Epoch;
use crate::job::{self, AgentLoopState, JobRun};
use crate::tmux::{self, Driver};

use super::stops::{CapabilityStop, dashboard_answerable_dialog};
use super::supervisor::{AdviceTarget, AdviseInFlight, AdviseStep};
use super::{JobScheduler, JobTick};

/// Consecutive supervisor invocations that produced no usable result (non-zero exit,
/// orphan, timeout) after which the feature LATCHES OFF for this session and future
/// decisions escalate without a model. Mirrors `ProgramNotifier`'s `DEAD_AFTER`:
/// one failure could be a blip, three in a row with no success between is a broken
/// transport. A hard SPAWN error latches immediately (nothing transient about "could not
/// start it"), exactly as the notifier treats a spawn error.
pub(super) const SUPERVISOR_DEAD_AFTER: usize = 3;
/// Consecutive refusals OF THE SAME DECISION after which the feature latches off (Rule 7's second
/// half). A refusal already escalates, so the cap only matters when a human keeps answering "keep
/// going" into the same unanswerable decision; past this the harness stops paying for an opinion it
/// has learned it will not get.
///
/// THE "SAME DECISION" PART IS LOAD-BEARING AND WAS NOT CHECKED. Measured on this machine's own
/// fleet: the `start-up` session latched with "3 consults in a row were unusable", and the three
/// refusals were THREE DIFFERENT questions — a coverage-floor choice, a milestone pick, and an
/// operator-role question the decider correctly declined as human-owned ("it must be answered by
/// the human, not auto-approved"). A decider declining three human-owned questions is the decider
/// WORKING. It switched itself off, persisted that in `state.json`, and every later decision
/// escalated with no verdict — which is what the human reported as "autopilot decider doesn't work".
///
/// IT APPLIES ONLY TO A VALID DECLINE. A broken reply protocol counts unconditionally; see
/// `advice_refused`.
///
/// AND EVEN A PERFECT KEY LEAVES THE REAL OVER-REACH: a third proper decline of ONE decision still
/// disables the decider for every unrelated decision afterwards. Suppressing that DECISION rather
/// than the feature is the better shape and is not built — it needs its own evidence, and the
/// recovery gap (nothing clears `latched`) is tracked in `docs/review-backlog.md`.
/// → `docs/decisions.md`, "three right refusals are not a broken decider".
pub(super) const SUPERVISOR_MAX_REFUSALS: u32 = 3;

/// How long a latched decider waits before it earns ONE probe consult.
///
/// The latch had NO RESET. `note_success` is the only thing that clears the streaks, and
/// `spawn_advice` starts no consult while latched, so a row latched once stayed latched for its
/// life — across every restart, because the flag is persisted. Measured on a real fleet: a session
/// carried `decider_latched` while every later decision escalated unreviewed, and the only way out
/// was editing `state.json` by hand.
///
/// ONE PROBE, NOT A REPRIEVE. The probe is an ordinary consult through the existing grant, floor and
/// nonce checks; a failure re-latches with a fresh clock, so the cost of a permanently broken
/// transport is one consult per hour rather than one per decision. Dropping the latch on restart was
/// tried first and refused by
/// `a_nonzero_exit_escalates_and_the_latch_never_falls_back_to_blanket_approval`, correctly: a
/// restarted daemon that forgot the latch could auto-approve on a transport already proved unusable.
/// A time-gated probe is not that — it re-earns the verdict rather than assuming it.
/// → `docs/decisions.md`, "a latched decider earns one probe, not a reprieve".
pub(super) const SUPERVISOR_LATCH_COOLDOWN_S: i64 = 3600;

/// Delivery health of this session's supervisor — the latch that stops retrying a broken
/// transport. Policy-eligible decisions then escalate rather than being auto-approved.
/// Mirrors `escalation::DeliveryHealth`, minus the atomics (a `JobScheduler` is owned by
/// one sweep thread, so plain fields suffice).
#[derive(Debug, Default)]
pub(super) struct AdviseHealth {
    /// Latched: stop consulting and escalate decisions that require a verdict.
    pub(super) latched: bool,
    pub(super) reason: Option<String>,
    /// Whether the one-line "supervisor is off" warning has been printed.
    pub(super) warned: bool,
    /// Consecutive no-result outcomes; any usable verdict resets it.
    pub(super) no_result_streak: usize,
    /// WHEN the latch went on, for [`SUPERVISOR_LATCH_COOLDOWN_S`]. Mirrors the ledger's
    /// `decider_latched_at` so the cooldown survives a restart.
    pub(super) latched_at: Option<Epoch>,
    /// Consecutive refusals. For a VALID decline (`SupervisorRefused`) this counts one decision,
    /// keyed by [`Self::refused_decision`]; for a broken reply protocol it counts unconditionally,
    /// because unusable output is unusable whatever was asked. See [`SUPERVISOR_MAX_REFUSALS`].
    pub(super) refusal_streak: u32,
    /// Which decision the current `refusal_streak` is about, as `m:<decision_fingerprint>` or
    /// `d:<identity_fingerprint>`, so a VALID decline of a different one restarts the count instead
    /// of adding to it. `None` while the streak is counting protocol failures, which are not about
    /// any one decision. In-memory only: the streak it guards is already in-memory, and only the
    /// LATCH is persisted.
    pub(super) refused_decision: Option<String>,
}

impl AdviseHealth {
    /// Print the "the supervisor is switched off" line at most once. A daemon sweeping
    /// every 500ms would otherwise repeat it forever, so the single line has to say
    /// everything a reader needs.
    pub(super) fn latch_off(&mut self, project_id: &str, why: &str, now: Epoch) {
        self.latched = true;
        self.latched_at = Some(now);
        self.reason = Some(why.to_string());
        if !self.warned {
            self.warned = true;
            eprintln!(
                "pmd: session supervisor disabled for {project_id}: {why} — low-stakes \
                 decisions now escalate without a model verdict; this warning is not repeated"
            );
        }
    }

    /// A consult produced a usable verdict: clear both streaks so past blips cannot
    /// accumulate into a latch-off of a supervisor that demonstrably works.
    pub(super) fn note_success(&mut self) {
        self.no_result_streak = 0;
        self.refusal_streak = 0;
        self.refused_decision = None;
        // A USABLE VERDICT CLEARS THE LATCH ITSELF, which is what makes the cooldown probe a
        // recovery rather than a gesture: the probe runs as an ordinary consult, and if it answers,
        // this is the path that turns the decider back on.
        self.latched = false;
        self.latched_at = None;
        self.reason = None;
        self.warned = false;
    }

    /// Give a latch inherited from an older build a cooldown clock, ONCE.
    ///
    /// A row latched before `decider_latched_at` existed arrives with `None`, so `probe_is_due` is
    /// false and it would stay latched for ever — the dead end this change removes, left in place
    /// for exactly the rows that already hit it. Stamping `now` grants ZERO consults at upgrade
    /// (`now - now == 0`) and the first probe falls due one cooldown later; `pmtui-codex` measured
    /// that. The latch itself stays ON, and an already open human stop stays human-owned. I rejected
    /// this at first, wrongly, believing it handed every pre-existing latch an immediate probe.
    /// → `docs/decisions.md`, "a latched decider earns one probe, not a reprieve".
    pub(super) fn adopt_legacy_latch(&mut self, now: Epoch) {
        if self.latched && self.latched_at.is_none() {
            self.latched_at = Some(now);
        }
    }

    /// Whether a latched decider may spend ONE probe consult now.
    pub(super) fn probe_is_due(&self, now: Epoch) -> bool {
        self.latched_at
            .is_some_and(|at| now.saturating_sub(at) >= SUPERVISOR_LATCH_COOLDOWN_S)
    }
}

impl JobScheduler {
    /// Recover a consult debt inherited from a daemon that died mid-consult. The reply cannot be
    /// validated after restart because its nonce and in-memory grant are gone, so recovery
    /// escalates the original audited question instead of manufacturing an approval.
    pub(super) fn recover_parked_advice(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
        parked: &job::ParkedAdvice,
    ) -> Result<AdviseStep> {
        let session = tmux::supervisor_session_name(&self.project_id, &self.work_dir, parked.seq);
        driver
            .terminate(&session)
            .with_context(|| format!("terminate interrupted decider session {session}"))?;
        if !self.cleanup_advice_artifacts(parked.seq) {
            bail!(
                "clean interrupted decider artifacts for {} sequence {}",
                self.project_id,
                parked.seq
            );
        }
        let audit = base
            .decider_runs
            .iter()
            .rev()
            .find(|run| run.seq == parked.seq && run.target == job::DeciderTarget::Marker)
            .cloned();
        let report_seq = base
            .advice_queue
            .iter()
            .find(|queued| parked.stop_ids.contains(&queued.stop_id))
            .map(|queued| queued.report_seq);
        let mut escalated = base.clone();
        escalated
            .advice_queue
            .retain(|queued| !parked.stop_ids.contains(&queued.stop_id));
        escalated.finish_decider_run(
            parked.seq,
            now,
            job::DeciderOutcome::Interrupted {
                reason: "daemon restarted before the decider reply could be validated".into(),
            },
        );
        if parked.pane_dialog {
            let until = now;
            escalated.run = JobRun::Monitoring { until };
            escalated.updated_at = now;
            escalated.last_status = Some(
                "a delegated interactive choice was interrupted by daemon restart; \
                 the live prompt will be rechecked"
                    .into(),
            );
            self.save_ledger(&mut escalated)?;
            self.run = JobRun::Monitoring { until };
            return Ok(AdviseStep::Yields(JobTick::Monitoring { until }));
        }
        if let Some(report_seq) = report_seq {
            escalated.finish_turn_review(report_seq, job::TurnReviewOutcome::Escalated);
        }
        let Some(audit) = audit else {
            let tick = self.park_stuck_kind(
                now,
                &escalated,
                crate::pmstate::StopKind::Capability,
                "a decider consult was interrupted by daemon restart, but its original question \
                 is unavailable; review the worker session"
                    .into(),
            )?;
            return Ok(AdviseStep::Yields(tick));
        };
        let status = "a decider consult was interrupted by daemon restart before its reply could \
                      be validated; the original decision is yours"
            .to_string();
        let tick = self.park_capability_stop(
            now,
            &escalated,
            CapabilityStop {
                id_tag: "advice",
                dialog: None,
                question: &audit.question,
                options: &audit.options,
                status,
            },
        )?;
        Ok(AdviseStep::Yields(tick))
    }

    /// A consult produced NO usable result (harness deadline, non-zero exit, orphaned
    /// session, unreadable signal). Rule 6: escalate to the human — never a silent retry,
    /// and never the old canned string pretending to be a decision — and count it toward
    /// the latch, which after [`SUPERVISOR_DEAD_AFTER`] in a row stops further model calls;
    /// later decisions still escalate.
    pub(super) fn advice_failed(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
        inflight: &AdviseInFlight,
        detail: String,
    ) -> Result<JobTick> {
        self.advise_health.no_result_streak += 1;
        if self.advise_health.no_result_streak >= SUPERVISOR_DEAD_AFTER {
            self.advise_health.latch_off(
                &self.project_id,
                &format!(
                    "{SUPERVISOR_DEAD_AFTER} consults in a row produced no result \
                     (last: {detail})"
                ),
                now,
            );
        }
        let refusal = Refusal::NoResult { detail };
        let mut audited = base.clone();
        audited.finish_decider_run(
            inflight.parked.seq,
            now,
            job::DeciderOutcome::Failed {
                reason: refusal.to_string(),
            },
        );
        self.park_advice_refusal(now, &audited, &inflight.consult, &inflight.target, &refusal)
    }

    /// A consult ANSWERED but the answer is not usable — it refused, echoed the wrong
    /// nonce, picked an out-of-range index, asked for something outside its grant, carried
    /// a control byte, or would merely have repeated itself (Rule 7). Escalate, and count
    /// it toward [`SUPERVISOR_MAX_REFUSALS`]: a refusal already reaches the human, so the
    /// cap only bites when a human keeps answering "keep going" into the same
    /// unanswerable decision, at which point paying for another opinion is waste.
    pub(super) fn advice_refused(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
        inflight: &AdviseInFlight,
        refusal: &Refusal,
    ) -> Result<JobTick> {
        // TWO DIFFERENT FAILURES ARRIVE HERE AND THEY GET DIFFERENT TREATMENT.
        //
        // `SupervisorRefused` is the decider DOING ITS JOB — declining a decision it judges not its
        // to make. A run of those only means "stop paying to re-ask THIS decision", so it is scoped
        // to one decision. Everything else in `Refusal` is a BROKEN REPLY PROTOCOL: no JSON, a wrong
        // nonce, an out-of-range index, control bytes. A run of those means the decider's output
        // cannot be used at all, whatever it was asked, so it counts unconditionally — exactly as it
        // did before. `pmtui-codex` caught the first cut of this scoping making three consults that
        // all exited 0 with NO JSON count 1,1,1 and never latch.
        //
        // The key is the SEMANTIC identity, not the question text. Also measured by `pmtui-codex`:
        // one worker row, an identical question and three different option sets latched the old
        // question-only key, and so did changing `context_ref` alone. `decision_fingerprint` covers
        // options, context, kind, risk and effect; `identity_fingerprint` covers a dialog's nearby
        // context, options, mode/class and checked set. The source tag keeps a marker key from ever
        // colliding with a dialog key. A verbatim re-ask with unchanged context and options after a
        // human says "keep going" is the case that must still accumulate, which is why this is not
        // keyed on `stop_ids`.
        // → `docs/decisions.md`, "three right refusals are not a broken decider".
        let scoped = matches!(refusal, Refusal::SupervisorRefused { .. });
        let decision = match &inflight.target {
            AdviceTarget::Marker {
                decision_fingerprint,
                ..
            } => format!("m:{decision_fingerprint}"),
            AdviceTarget::Dialog { dialog, .. } => {
                format!("d:{}", dialog.identity_fingerprint())
            }
        };
        if !scoped || self.advise_health.refused_decision.as_deref() == Some(decision.as_str()) {
            self.advise_health.refusal_streak += 1;
            if !scoped {
                self.advise_health.refused_decision = None;
            }
        } else {
            self.advise_health.refused_decision = Some(decision);
            self.advise_health.refusal_streak = 1;
        }
        if self.advise_health.refusal_streak >= SUPERVISOR_MAX_REFUSALS {
            self.advise_health.latch_off(
                &self.project_id,
                &format!(
                    "{SUPERVISOR_MAX_REFUSALS} consults in a row were unusable \
                     (last: {refusal})"
                ),
                now,
            );
        }
        let mut audited = base.clone();
        audited.finish_decider_run(
            inflight.parked.seq,
            now,
            job::DeciderOutcome::Refused {
                reason: refusal.to_string(),
            },
        );
        self.park_advice_refusal(now, &audited, &inflight.consult, &inflight.target, refusal)
    }

    /// Park `Blocked` on ONE stop carrying the WORKER's real question + options, so the
    /// human answers the ACTUAL decision rather than a summary of a harness failure. The
    /// refusal reason rides in `last_status`, where the dashboard shows it.
    ///
    /// Kind: [`StopKind::Capability`], and Rule 2 makes that non-negotiable. It must NOT
    /// be `WorkerStuck` (nor `Ambiguity`/`ExpertNeeded`): all three floor to `Medium` in
    /// [`crate::policy::effective_risk_kind`], and `(Autopilot, Medium) => AutoFlow` —
    /// so the refusal would AUTO-APPROVE the very decision being refused, which is the
    /// one outcome that must never happen here. `Capability` is forced `Hard`, and `Hard`
    /// escalates on BOTH tiers. It is also the honest label: it means precisely "the
    /// harness cannot decide this itself". `park_dialog` records the same trap.
    pub(super) fn park_advice_refusal(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
        consult: &Consult,
        target: &AdviceTarget,
        refusal: &Refusal,
    ) -> Result<JobTick> {
        let (id_tag, dialog, question, options, instruction) = match target {
            AdviceTarget::Dialog { dialog, .. } => (
                "dialog",
                Some(dialog),
                // The whole question, for the human who now has to answer it.
                std::borrow::Cow::Owned(dialog.display_question()),
                dialog.options.as_slice(),
                if !dashboard_answerable_dialog(dialog) {
                    "Attach to the session and answer it there"
                } else {
                    "Answer it here or attach to the session"
                },
            ),
            AdviceTarget::Marker { .. } => {
                // A worker may raise a stop with options but no prose; say something true
                // rather than persisting a blank question (`open_stop` would normalize it
                // to `None`, leaving the human a list of options and no context).
                let question = if consult.question.trim().is_empty() {
                    "the agent paused on a low-stakes decision it did not phrase as a question"
                } else {
                    &consult.question
                };
                (
                    "advice",
                    None,
                    std::borrow::Cow::Borrowed(question),
                    consult.options.as_slice(),
                    "Answer it here",
                )
            }
        };
        let status =
            format!("a low-stakes decision could not be auto-resolved — {refusal}. {instruction}");
        let mut escalated = base.clone();
        if let AdviceTarget::Marker {
            stop_ids,
            report_seq,
            ..
        } = target
        {
            escalated
                .advice_queue
                .retain(|queued| !stop_ids.contains(&queued.stop_id));
            escalated.finish_turn_review(*report_seq, job::TurnReviewOutcome::Escalated);
        }
        self.park_capability_stop(
            now,
            &escalated,
            CapabilityStop {
                id_tag,
                dialog,
                question: &question,
                options,
                status,
            },
        )
    }
}
