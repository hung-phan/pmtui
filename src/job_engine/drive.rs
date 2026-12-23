//! The DRIVE path: what one tick may do to the live session — the defer gates, the
//! Idle/Busy reading of the pane, the short rechecks, and the stall backstop. One unit
//! because every guard here answers one question: may a nudge be typed right now?

use anyhow::Result;

use crate::clock::Epoch;
use crate::job::{self, AgentLoopState, AutopilotEventKind, HoldReason, JobRun};
use crate::pmstate::StopKind;
use crate::registry::Engine;
use crate::state::{Config, RiskClass, TurnSignalHealth, turn_signal_health};
use crate::tmux::{self, Driver, PaneActivity};

use super::marker::UnresolvedAdvice;
use super::session::{EnsureOutcome, LAUNCH_GRACE_S};
use super::supervisor::{AdviceSpawn, AdviseStep, DeciderSkip, SUPERVISOR_TIMEOUT_S};
use super::{JobScheduler, JobTick};

/// Busy-recheck interval: when the pane is mid-response (or a transient tmux
/// capture/send error occurred), re-park `Monitoring` this soon and try again — never
/// nudge into a busy pane, but come back promptly once it goes idle.
pub(crate) const BUSY_RECHECK_S: i64 = 5;
/// How many CONSECUTIVE `PaneActivity::Idle` observations the heartbeat needs before it
/// types into the live pane. Two, because `classify_pane` reads busy almost entirely off the
/// spinner line, so a claude state that is working while showing neither an in-progress
/// ellipsis nor a live counter reads Idle (one such false-Idle window has already been found:
/// the warm-up `✻ Mustering…`, which carried no counter; the FINISHED forms like
/// `✻ Cogitated for 20s` deliberately do not count as Busy). Two captures
/// [`BUSY_RECHECK_S`] apart make a single misread harmless, at a cost of at most 5s per
/// cadence tick.
pub(super) const IDLE_CONFIRMATIONS_REQUIRED: u32 = 2;
/// Stall backstop: once the pane has been CONTINUOUSLY Busy with no progress (no idle
/// prompt, no marker bump, no human present) for 30 min, ESCALATE a human-dismissable
/// `Stuck` instead of re-parking [`BUSY_RECHECK_S`] forever. Deliberately not
/// `max_wall_clock_s`, which bounds a session that IS progressing. Catches a wedged agent
/// and a bad `--resume` (an ERROR prompt classifies Busy forever and advances no nudge).
pub(super) const DEFAULT_STALL_BUSY_S: u64 = 1800;
/// FO-2 (Milestone D) marker-less-recheck backstop (K): after this many CONSECUTIVE
/// completed-turn-but-marker-less rechecks the loop escalates a `WorkerStuck` — a FAST
/// bound independent of the 30-min `DEFAULT_STALL_BUSY_S` and of `max_wakes`. Reset on any
/// accepted marker bump and on `on_blocked`.
pub(super) const MARKER_LESS_RECHECK_MAX: u32 = 3;

/// How long an OWED REPORT may stand before the human is told: 45 minutes, and three missed
/// check-ins at the 300s default cadence. Deliberately LONGER than [`DEFAULT_STALL_BUSY_S`]
/// because this is the OUTER bound for when both finer mechanisms are blind — a turn-end
/// hook that never fires, and a pane whose output keeps rebasing the stall window. Measured:
/// a live session was held in silence for 3033 seconds and freed only by its pane dying.
pub(super) const REPORT_DEBT_CEILING_S: i64 = 2700;

impl JobScheduler {
    /// The DRIVE path, run for `Idle`, a due `Monitoring`, and the `Running` re-drive. The
    /// numbered step comments in the body own the ordering constraints; the gates that defer
    /// (human present, cold start) consume NO state — no `self.run`, no budget, no answer.
    pub(super) fn drive(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
        config: &Config,
    ) -> Result<JobTick> {
        // 1. Defer gates — never nudge into a chatting/attached pane; consume nothing.
        if self.human_present(driver, now) {
            // Pause the wall-clock window (a human actively here is a "touch"), exactly
            // as the old Monitoring-defer did. `wakes`/answers/`pending_context`/the
            // ledger are all untouched, and `self.run` is NOT mutated.
            if self.window_start.is_some() {
                self.window_start = Some(now);
            }
            // AND START THE REPORT-DEBT CREDIT. This gate returns below, so nothing fires while
            // they are here — the fault was the FIRST sweep after they left, which counted their
            // whole attach as the agent's silence.
            self.human_present_since.get_or_insert(now);
            // A human attached is not a stall: the pane looks Busy because they're
            // typing/thinking, so clear the stall backstop timer. A human owning the pane
            // also voids any earlier Idle observations (they may have typed since), so the
            // confirmation gate must re-earn both of them after they leave.
            self.busy_since = None;
            self.reset_idle_gate();
            // A human touch is a fresh start for the no-progress run too (slice 1): they may be
            // making the changes themselves, and the next nudge must re-baseline the tree.
            self.reset_no_progress();
            // NOTE: do NOT re-baseline `turns_at_nudge` here. It means "turn count at our last
            // NUDGE", and `turn_in_progress()` (turn_signal <= turns_at_nudge) reads a
            // re-baselined equality as "a turn is in progress". Once the human detaches from an
            // IDLE agent the turn count never climbs past that re-baseline, so `turn_in_progress`
            // stayed true forever, held the drive in `busy_recheck(TurnInProgress)`, and the agent
            // was NEVER nudged again (the 2026-08-21 "monitoring · confirming…" wedge). Human turns
            // cannot cause a spurious `WorkerStuck`: `marker_less_recheck` nudges (resetting the
            // baseline) before it escalates, and a genuinely wedged agent is still caught by the
            // busy-stall backstop. So the nudge baseline is left untouched while a human is here.
            // FREEZE an in-flight consult, for the same reason the window above is paused:
            // this gate returns before `advise_step`, so while a client is attached the
            // consult is neither polled nor reaped and its deadline would run down
            // unattended. Granted ONCE — see [`AdviseInFlight::frozen`] for why.
            if let Some(inflight) = self.advise.as_mut()
                && !inflight.frozen
            {
                inflight.frozen = true;
                inflight.deadline = now + SUPERVISOR_TIMEOUT_S;
            }
            let until = match &self.run {
                JobRun::Monitoring { until } => *until,
                _ => now, // Idle / re-drive → a benign "will re-check" signal
            };
            return Ok(JobTick::Monitoring { until });
        }

        // 2. Ensure the persistent session is alive (launch once).
        match self.ensure_session(driver, now, base)? {
            EnsureOutcome::JustLaunched => {
                // Cold-start grace: `ensure_session` already parked `Monitoring{grace}`
                // + persisted the (possibly minted) conversation id. Do NOT nudge a
                // still-booting claude this tick.
                return Ok(JobTick::Monitoring {
                    until: now + LAUNCH_GRACE_S,
                });
            }
            EnsureOutcome::AlreadyUp => {}
        }

        // 2.2. Bounded-runtime backstop: this tick is doing WORK on a live session, so it
        // opens the wall-clock window and can spend it. Runs BEFORE the marker disposer
        // deliberately — a budget a marker bump can always postpone is not a budget, which
        // is exactly how a self-napping agent used to run unbounded (see
        // `budget_backstop`). Nothing is lost by pre-empting the disposer: the marker
        // watermark is untouched, so the same bump is disposed on the first tick after the
        // human answers.
        if let Some(tick) = self.budget_backstop(now, base)? {
            return Ok(tick);
        }

        // 2.5. Dispose a fresh marker bump (Slice 2). The session is confirmed alive
        // here (past the cold-start early-return) and no human is present (past the
        // defer gate), so the agent's latest self-assessment legitimately decides this
        // tick: a `Blocked`/`Monitoring` bump parks/escalates and WINS the tick (no
        // nudge); a `Working` bump / auto-flow / no-marker falls through to the
        // heartbeat nudge below.
        if let Some(tick) = self.observe_marker(driver, now, base, config)? {
            return Ok(tick);
        }
        // 2.6. The SUPERVISOR step (m20). A consult spawned by the auto-flow branch of
        // `dispose_report` is detached, so it resolves on a LATER sweep — here. It sits
        // AFTER the marker disposer so a fresh marker bump always outranks a pending
        // consult (the agent moving on makes the consult moot, and `dispose_report`
        // abandons it), and BEFORE the pane classify below so a nudge can never be typed
        // while the harness still has nothing to say. `Yields` returns the tick as-is;
        // `Applied` has just written the answer to `pending_context`, so the ordinary
        // idle-gated nudge below delivers it through the ONE carrier.
        let advised = self.advise_step(driver, now, base)?;
        if let AdviseStep::Yields(tick) = advised {
            return Ok(tick);
        }
        // `observe_marker` may have persisted a `Working`/auto-flow disposition
        // (`last_marker_seq`, `last_status`, `continuations`, a codex `conversation_id`,
        // or `pending_context`), and `advise_step` may have appended a supervisor answer
        // to `pending_context`. Reload so the nudge below carries either forward instead
        // of clobbering it with the stale pre-dispose `base`. With no marker file and no
        // applied advice this path is byte-identical to today.
        let base_owned;
        let base = if self.last_marker_stamp.is_some() || matches!(advised, AdviseStep::Applied) {
            base_owned = job::load(&self.paths)?.unwrap_or_else(|| base.clone());
            &base_owned
        } else {
            base
        };

        // A marker may carry several ordinary decisions. Each gets its own consult and verdict;
        // successful answers accumulate in pending_context, and the worker is nudged only after
        // the durable queue is empty. This also resumes queued local decisions after the human
        // answers a co-reported hard stop.
        if !base.advice_queue.is_empty() {
            let queued: Vec<(String, crate::worker::StopDraft)> = base
                .advice_queue
                .iter()
                .map(|item| (item.stop_id.clone(), item.draft.clone()))
                .collect();
            match self.spawn_advice(
                driver,
                now,
                base,
                &queued,
                config.decider_engine,
                config.decider_model.as_deref(),
            )? {
                AdviceSpawn::Spawned(tick) => return Ok(tick),
                AdviceSpawn::Unconsultable => {
                    return self.park_unresolved_auto_stops(
                        now,
                        base,
                        config,
                        UnresolvedAdvice {
                            report_seq: base.advice_queue[0].report_seq,
                            stops: &queued[..1],
                            reason: "the current queued decision is malformed, oversized, or \
                                     otherwise not safely consultable; it needs human review",
                            preserve_queued_siblings: true,
                        },
                    );
                }
                AdviceSpawn::Empty | AdviceSpawn::Unavailable => {}
            }
            let unavailable_reason = self
                .advise_health
                .reason
                .as_deref()
                .map(|reason| {
                    format!("decider is latched off ({reason}); queued decisions need you")
                })
                .unwrap_or_else(|| {
                    "decider unavailable; the remaining queued decisions need you".into()
                });
            return self.park_unresolved_auto_stops(
                now,
                base,
                config,
                UnresolvedAdvice {
                    report_seq: base.advice_queue[0].report_seq,
                    stops: &queued,
                    reason: &unavailable_reason,
                    preserve_queued_siblings: false,
                },
            );
        }

        // 2.9. LIVENESS before pixels: a capture is only evidence about a pane that is
        // still alive, so the dead-pane probe runs BEFORE the capture below is trusted.
        // A `remain-on-exit` corpse keeps drawing the last bare `❯` it painted, which
        // `classify_pane` reads as Idle — so without this the harness cheerfully nudges a
        // process that exited, forever. See `dead_pane_escalation`.
        if let Some(tick) = self.dead_pane_escalation(driver, now, base)? {
            return Ok(tick);
        }

        // 3. Already up: read the pane ONCE, then dispose it.
        let session = self.loop_session();
        match driver.capture_tail(&session, 40) {
            Ok(capture) => {
                // 3a. A blocking DIALOG is checked BEFORE the Idle/Busy disposition: a dialog
                // pane draws no bare prompt and no busy marker, so `classify_pane` falls to
                // its conservative Busy default and the heartbeat would re-park forever until
                // `DEFAULT_STALL_BUSY_S` fired a MISLEADING "wedged / no progress" `Stuck`
                // half an hour late. Sits AFTER the human-present gate (they can answer it
                // themselves) and AFTER the marker disposer, which keeps its precedence.
                if let Some(dialog) = tmux::classify_dialog(&capture) {
                    let policy_decision = crate::policy::decide_kind(
                        config.autonomy,
                        StopKind::Ambiguity,
                        RiskClass::Medium,
                    );
                    // `authority_text`, NOT `question`: a wrapped question leaves its marker in
                    // the head row the scan discarded, and asking about the fragment let an
                    // `AutoFlow` session answer a publish dialog from the decider.
                    let authority_marker =
                        crate::advise::hard_floor_hit_in(&dialog.authority_text(), &dialog.options);
                    if policy_decision == crate::policy::Decision::AutoFlow
                        && dialog.class == tmux::PaneDialogClass::DelegableChoice
                        && authority_marker.is_none()
                        && let Some(tick) = self.spawn_dialog_advice(
                            driver,
                            now,
                            base,
                            dialog.clone(),
                            config.decider_engine,
                            config.decider_model.as_deref(),
                        )?
                    {
                        return Ok(tick);
                    }
                    let reason = if policy_decision != crate::policy::Decision::AutoFlow {
                        "tier policy requires human ownership; no decider was called".into()
                    } else if dialog.class != tmux::PaneDialogClass::DelegableChoice {
                        // Before the marker: a HumanOnly dialog never reached the guard, and a
                        // marker from a heading row (a path, a tool name) would misname the cause.
                        "terminal dialog classification requires human ownership; no decider was \
                         called"
                            .into()
                    } else if let Some(marker) = authority_marker {
                        format!(
                            "terminal authority guard matched `{marker}`; no decider was called"
                        )
                    } else if dialog.selected_index.is_none() {
                        "terminal dialog has no stable selected option; no decider was called"
                            .into()
                    } else {
                        "decider unavailable or dialog not safely consultable; no decider was called"
                            .into()
                    };
                    let human_owned_surface = authority_marker.is_some()
                        || dialog.class != tmux::PaneDialogClass::DelegableChoice
                        || dialog.selected_index.is_none();
                    let audit_kind = if human_owned_surface {
                        StopKind::Capability
                    } else {
                        StopKind::Ambiguity
                    };
                    let audit_risk = if human_owned_surface {
                        RiskClass::Hard
                    } else {
                        RiskClass::Medium
                    };
                    let mut audited = base.clone();
                    self.record_decider_skip(
                        &mut audited,
                        now,
                        DeciderSkip {
                            engine: config.decider_engine,
                            model: config.decider_model.as_deref(),
                            target: job::DeciderTarget::Dialog,
                            question: &dialog.display_question(),
                            options: &dialog.options,
                            policy: job::DeciderPolicy {
                                kind: audit_kind,
                                labelled_risk: RiskClass::Medium,
                                effective_risk: audit_risk,
                            },
                            reason,
                            reported_kind: None,
                            effect: None,
                        },
                    );
                    return self.park_dialog(now, &audited, dialog);
                }
                // The idle verdict reads a styled capture of its own, so it can tell Claude's
                // dim hint from a person's draft; the readers above keep the plain text.
                match styled_hold(driver, &session) {
                    (PaneActivity::Idle, _) => self.idle_observed(driver, now, base, &capture),
                    // Busy: re-check soon, consume nothing (no nudge, no budget, no answer)
                    // — but run the stall backstop so a Busy-forever pane can't hang
                    // silently. The REASON comes from the same frame that classified it.
                    (PaneActivity::Busy, reason) => {
                        self.busy_pane_recheck(now, base, &capture, reason)
                    }
                }
            }
            // A transient capture error must not wedge the session: treat as Busy and
            // re-check next sweep (constraint: transient tmux errors defer, not error).
            // A truly transient error self-heals — the next successful Idle capture
            // resets `busy_since` via `nudge`.
            Err(_) => self.busy_recheck(now, base, HoldReason::Transient),
        }
    }

    /// Whether the turn we last nudged is provably STILL running: the turn-complete signal
    /// exists and its byte count has NOT advanced past [`JobScheduler::turns_at_nudge`].
    /// `false` when the hook is unwired, there is no baseline, or a turn HAS completed — all
    /// defer to the fingerprint gate, because a human on the same hooked session drives the
    /// SAME process, so a higher count proves only that SOME turn ended since our nudge.
    fn turn_in_progress(&self) -> bool {
        match (
            std::fs::metadata(self.paths.turn_signal())
                .map(|m| m.len())
                .ok(),
            self.turns_at_nudge,
        ) {
            (Some(now), Some(base)) => now <= base,
            _ => false,
        }
    }

    /// FO-2: whether a turn has COMPLETED since our last nudge — the turn-complete signal
    /// exists AND its byte count has advanced PAST [`JobScheduler::turns_at_nudge`]. The
    /// exact inverse of `turn_in_progress`'s `now <= base`. Returns `false` with no baseline
    /// or no signal file (hook unwired), so a build without the turn-end event holds instead of
    /// relaxing — see the awaiting-report arm for why pixels cannot stand in here, and
    /// `report_debt_backstop` for what bounds that hold.
    fn turn_finished_since_nudge(&self) -> bool {
        match (
            std::fs::metadata(self.paths.turn_signal())
                .map(|m| m.len())
                .ok(),
            self.turns_at_nudge,
        ) {
            (Some(now), Some(base)) => now > base,
            _ => false,
        }
    }

    /// Handle an Idle observation on the due heartbeat path, behind the two-observation gate
    /// ([`IDLE_CONFIRMATIONS_REQUIRED`]). The first Idle only ARMS it: re-park
    /// [`BUSY_RECHECK_S`] and consume NOTHING. Only a second Idle whose transcript is
    /// byte-identical nudges, so a pane still STREAMING an answer re-arms instead.
    ///
    /// Deliberately NOT through [`JobScheduler::busy_recheck`]: an awaiting-confirmation tick
    /// must neither open nor advance `busy_since` (it would trip a bogus `Stuck`), and must
    /// not CLEAR it either — a pane alternating Busy/Idle never reaches two consecutive Idles,
    /// so clearing here would disarm the backstop forever. The nudge is what clears it.
    fn idle_observed(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
        capture: &str,
    ) -> Result<JobTick> {
        // AWAITING A REPORT ⇒ THE AGENT IS STILL WORKING, whatever the pane looks like (the
        // user's rule, quoted at `job.rs`'s `awaiting_report`). The pane heuristic infers from
        // pixels, and an agent deep in a long tool call can draw a bare composer; typing then
        // reaches a CLI that queues the text and runs it after the turn in flight. NOT a
        // deadlock: this routes through `busy_recheck`, so `DEFAULT_STALL_BUSY_S` still
        // escalates a dismissable `Stuck`. Costs one nudge of throughput for an agent that
        // finishes a wake without writing its marker.
        if base.awaiting_report() {
            // AN OWED REPORT ACCRUES, WHATEVER THE PANE PAINTS — see `report_debt_backstop`. First,
            // because every other branch below parks, and one of them parks in a place that opens no
            // stall window at all.
            if let Some(tick) = self.report_debt_backstop(now, base)? {
                return Ok(tick);
            }
            // WHAT COUNTS AS PROOF THE TURN ENDED, per engine.
            //
            // CLAUDE: only the turn-end hook. Its bare prompt stays visible through a long
            // silent tool call, so an idle-looking pane proves nothing — authorising the
            // recovery nudge on two byte-stable idle captures was tried and reverted, because
            // it is the case `nudge::a_working_agent_is_never_nudged_again_until_it_reports`
            // forbids. `report_debt_backstop` above is what stops the hold being forever.
            //
            // CODEX: its own pane. `esc to interrupt` is FIXED CHROME above its composer for
            // as long as a turn runs (measured through a 25s SILENT `sleep`: present for 27s,
            // gone the instant the turn ended, and 4th from the bottom so well inside
            // `PANE_TAIL_LINES`), so a CONFIRMED-idle codex pane really does mean the turn is
            // over — and its turn-end hook is not dependable enough to wait on: on one resumed
            // session `turn-complete` grew once across ~seven reports and held it 51 minutes.
            if self.engine == Engine::Codex || self.turn_finished_since_nudge() {
                if !self.idle_confirmation_ready(capture) {
                    return self.park_idle_confirmation(now, base);
                }
                return self.marker_less_recheck(driver, now, base);
            }
            return self.pane_progress_recheck(now, base, capture, HoldReason::AwaitingReport);
        }
        // TURN-END EVENT GATE: while NO turn has completed since our last nudge the agent is
        // provably still working, so block EVEN IF `classify_pane` reads Idle — the edge the
        // pane heuristic misses. See `turn_in_progress` for why the positive direction is not
        // trusted. Codex is exempt: it paints an explicit busy banner, so once it has reported
        // and the pane is twice stable-idle, an unchanged optional notify byte is stale.
        if self.engine != Engine::Codex && self.turn_in_progress() {
            return self.pane_progress_recheck(now, base, capture, HoldReason::TurnInProgress);
        }
        // CONTENT-STABILITY GATE: the two confirming observations must show the SAME
        // transcript, not merely both classify Idle. `classify_pane` returns Idle for a claude
        // STREAMING an answer, for many consecutive frames; a streaming transcript GROWS
        // between the two captures, so a change RE-ARMS the gate — independent of any spinner.
        if !self.idle_confirmation_ready(capture) {
            return self.park_idle_confirmation(now, base);
        }
        // NO-PROGRESS circuit breaker (slice 1): the pane is confirmed idle and we are about to
        // nudge — first check whether the agent has actually changed the repository since the last
        // nudge. If the working tree has been byte-identical across `no_progress_threshold`
        // consecutive nudges, the agent is spinning (idle at its prompt but producing nothing), so
        // escalate a human-dismissable `Stuck` instead of nudging it forever. Inert unless the tree
        // is a git repo AND the feature is enabled; a git error disables it for this tick.
        if let Some(tick) = self.no_progress_backstop(now, base)? {
            return Ok(tick);
        }
        // The heartbeat path: no human answer just landed (that is `resume_with_answer`'s job),
        // and this is not a marker-less-finish correction (that is `marker_less_recheck`'s).
        self.nudge(driver, now, base, false, false)
    }

    fn idle_confirmation_ready(&mut self, capture: &str) -> bool {
        let fingerprint = tmux::idle_fingerprint(capture);
        if self.last_idle_fingerprint == Some(fingerprint) {
            self.idle_confirmations = self.idle_confirmations.saturating_add(1);
        } else {
            self.idle_confirmations = 1;
        }
        self.last_idle_fingerprint = Some(fingerprint);
        self.idle_confirmations >= IDLE_CONFIRMATIONS_REQUIRED
    }

    fn park_idle_confirmation(&mut self, now: Epoch, base: &AgentLoopState) -> Result<JobTick> {
        let until = now + BUSY_RECHECK_S;
        self.persist_run(
            base,
            now,
            JobRun::Monitoring { until },
            Some(AutopilotEventKind::Held(HoldReason::IdleUnconfirmed)),
        )?;
        Ok(JobTick::Monitoring { until })
    }

    /// A turn COMPLETED since our last nudge but the agent wrote NO fresh marker. The hook has
    /// PROVEN the turn ended, so nudging cannot interrupt work: deliver ONE targeted nudge
    /// naming the miss. The counter bounds marker-less FINISHES, not passive rechecks — each
    /// nudge resets `turns_at_nudge`, so it can only re-trigger after another whole turn with
    /// no marker — and at [`MARKER_LESS_RECHECK_MAX`] escalates a dismissable `WorkerStuck`.
    /// Does NOT open `busy_since`: an idle pane is not a Busy stall.
    fn marker_less_recheck(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
    ) -> Result<JobTick> {
        // Void any armed Idle observations, exactly as busy_recheck does: the turn-end hook — not
        // the pixel gate — is what proved this finish, and whichever branch we take next
        // (escalate, or nudge which resets it again) must not inherit a stale confirmation.
        self.reset_idle_gate();
        let mut next = base.clone();
        next.marker_less_rechecks = next.marker_less_rechecks.saturating_add(1);
        if next.marker_less_rechecks >= MARKER_LESS_RECHECK_MAX {
            // The bounded backstop, independent of DEFAULT_STALL_BUSY_S / max_wakes. Reached only
            // after the agent has finished this many turns and reported on NONE of them, despite
            // being nudged each time. `park_stuck_kind` clones `next` (carrying the final count)
            // and persists it.
            let reason = format!(
                "finished {} turns without ever writing its decision marker — it may be stuck or \
                 not reporting; close it, or answer to keep it going",
                next.marker_less_rechecks
            );
            return self.park_stuck_kind(now, &next, StopKind::WorkerStuck, reason);
        }
        // Under the bound: nudge with the `marker_less_finish` flag set. `nudge` clones `next`
        // (carrying the incremented count — it never resets `marker_less_rechecks`), resets the
        // idle gate, parks the cadence, and bumps `wakes`, so this correction is a first-class
        // nudge that still counts toward the wake budget.
        self.nudge(driver, now, &next, false, true)
    }

    /// Recheck a positively captured Busy pane, accounting for meaningful transcript
    /// progress. A changed normalized fingerprint restarts inactivity from `now`; spinner
    /// timers, token counters and footer churn normalize away and cannot keep a wedged pane
    /// alive.
    /// `reason` is a PARAMETER because a non-idle pane is not always a working agent: an idle pane
    /// holding the human's own draft classifies `Busy` at the send gate and must not be reported as
    /// one. The fingerprint still comes from the PLAIN capture either way.
    pub(super) fn busy_pane_recheck(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
        capture: &str,
        reason: HoldReason,
    ) -> Result<JobTick> {
        self.pane_progress_recheck(now, base, capture, reason)
    }

    fn pane_progress_recheck(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
        capture: &str,
        reason: HoldReason,
    ) -> Result<JobTick> {
        let fingerprint = tmux::progress_fingerprint(capture);
        if self.busy_since.is_none() || self.last_busy_progress_fingerprint != Some(fingerprint) {
            self.busy_since = Some(now);
            self.last_busy_progress_fingerprint = Some(fingerprint);
        }
        self.busy_recheck(now, base, reason)
    }

    /// THE CEILING ON AN OWED REPORT — a SECOND clock, because it measures a different thing.
    /// `busy_since` answers "has this pane shown no progress", and `pane_progress_recheck`
    /// rightly rebases it whenever the transcript grows; "the agent has not reported since we
    /// spoke to it" is settled only by a report, never by output. Measuring it on `busy_since`
    /// held a live session's `awaiting_report` for 3033s against a 1800s threshold, because its
    /// codex pane kept redrawing while it shut down.
    ///
    /// Measured on [`AgentLoopState::nudged_at`], which every site that OPENS a debt writes.
    /// NOT on `turn_trace`'s open entry — its trigger enum is `Heartbeat`-only, so the
    /// dialog-answer and applied-verdict paths would have gone unbounded — and not on
    /// `busy_since`, which a daemon restart forgets while a session held in silence outlives.
    fn report_debt_backstop(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
    ) -> Result<Option<JobTick>> {
        let Some(since) = base.nudged_at else {
            return Ok(None);
        };
        // MINUS WHAT A HUMAN HELD DURING THIS DEBT EPISODE. `nudged_at` is re-stamped at every
        // nudge, so a credit that accumulated over the process's life grew with every attach pmd
        // ever saw and made the ceiling unreachable — disabling the backstop rather than pausing
        // it. The credit counts only while it belongs to the SAME `nudged_at` it was banked
        // against. Found by review, which is also where the measurement came from: a 45-minute
        // morning attach otherwise bought the afternoon's silence 45 extra minutes.
        let credit = if base.credited_nudge == Some(since) {
            base.human_held_for
        } else {
            0
        };
        let owed_for = (now - since - credit).max(0);
        if owed_for < REPORT_DEBT_CEILING_S {
            return Ok(None);
        }
        // WHOSE SILENCE IS IT? The ceiling fires for two different faults, and blaming the agent for
        // ours is how a session degrades for weeks without anyone looking: with a dead turn-end hook
        // the hold is not an agent that went quiet, it is pmd unable to see that any turn ended, and
        // it recurs EVERY cadence for as long as the session lives. Naming the cause is the whole
        // point — `pmd doctor` already knows this fault, but a diagnostic you have to think to run
        // never reaches the human watching a dashboard say "not reporting".
        if let Some(reason) = self.blind_turn_signal_reason(base) {
            let tick = self.park_stuck_kind(now, base, StopKind::Capability, reason)?;
            return Ok(Some(tick));
        }
        // Human-dismissable, and named for what it IS: silence since the last nudge, not a verdict
        // about the work. The agent may well be mid-task; what it has not done is say so.
        let tick = self.park_stuck(
            now,
            base,
            format!(
                "the agent has not reported in {owed_for}s since it was last nudged — it may be \
                 stuck or not reporting; close it, or answer to keep it going"
            ),
        )?;
        Ok(Some(tick))
    }

    /// Why the ceiling was reached when the cause is OURS rather than the agent's: the
    /// turn-end hook this session depends on is not firing, so `turn_finished_since_nudge` can
    /// never go true and every awaiting-report hold runs the full [`REPORT_DEBT_CEILING_S`].
    ///
    /// `None` — keep the generic "the agent has not reported" wording — where the hook is not
    /// the provable cause: CODEX (its hold ends on its own `esc to interrupt` chrome, so a
    /// codex session at the ceiling had a pane that never confirmed idle), a FRESH session (no
    /// signal file and almost no reports is indistinguishable from one that has not finished a
    /// turn), and a HEALTHY hook. Filed [`StopKind::Capability`] rather than `Stuck` for the
    /// reason `park_dialog` gives; both are always-`Hard`, so only the framing changes.
    fn blind_turn_signal_reason(&self, base: &AgentLoopState) -> Option<String> {
        if self.engine == Engine::Codex {
            return None;
        }
        match turn_signal_health(&self.paths.turn_signal(), base.report_generation) {
            TurnSignalHealth::NeverFired { reports } => Some(format!(
                "this session's turn-end hook has never fired across {reports} reports, so pmd \
                 cannot tell when a turn ends and every check-in now waits the full \
                 {REPORT_DEBT_CEILING_S}s — restart the session to relaunch it with the hook"
            )),
            // COUNTS, NOT A CAUSE. This arm fires on a LIFETIME shortfall, which cannot tell a hook
            // that is failing NOW from one that failed a thousand reports ago and recovered — so it
            // states what is known and leaves the verdict to the reader. The old wording said "pmd
            // misses most turn ends … restart the session", which is false wherever the ratio first
            // fires (20 missing of 100 is not "most") and prescribes a restart that fixes nothing
            // when the deficit is stale. → `docs/decisions.md`, "a shortfall is a ratio, not a
            // count".
            //
            // AND A SIGNAL SINCE THE NUDGE REFUTES THE CLAIM OUTRIGHT. `turn_count_at_nudge` is the
            // byte count at the nudge this debt belongs to, so `turns` above it means the hook
            // fired for the very turn the ceiling is about: the hold survived for another reason
            // (`idle_confirmation_ready` never got two matching captures), and blaming the hook
            // would be a misattribution. An ABSENT baseline cannot support a no-advance claim
            // either. Both fall through to the generic "has not reported" stop, which is true
            // whatever the cause. Traced by `pmtui-codex`, which also showed the ceiling is reached
            // with `turn_finished_since_nudge()` TRUE, because `report_debt_backstop` runs at
            // `:406` and returns before the byte is consulted at `:423` — so this is reachable, not
            // a belt.
            TurnSignalHealth::Partial { turns, reports }
                if base.turn_count_at_nudge.is_some_and(|at| turns <= at) =>
            {
                Some(format!(
                    "this session's turn-end hook has fired {turns} times across {reports} \
                     reports, and none since pmd last nudged it, so pmd could not tell that a turn \
                     ended and waited the full {REPORT_DEBT_CEILING_S}s — the agent may be \
                     mid-task; a restart relaunches the hook if the hook is the fault"
                ))
            }
            TurnSignalHealth::Partial { .. } => None,
            TurnSignalHealth::Fresh | TurnSignalHealth::Healthy { .. } => None,
        }
    }

    /// Recheck WITHOUT nudging or consuming any budget/answer, but FIRST run the stall
    /// backstop: the first Busy observation opens `busy_since`, and once the pane has been
    /// continuously Busy with no intervening progress for [`DEFAULT_STALL_BUSY_S`] this
    /// escalates a dismissable `Stuck` instead of re-parking forever. Any sign of life resets.
    pub(super) fn busy_recheck(
        &mut self,
        now: Epoch,
        base: &AgentLoopState,
        reason: HoldReason,
    ) -> Result<JobTick> {
        // Busy voids the confirmation gate: the two Idle observations that authorise a
        // nudge must be CONSECUTIVE. This is the single funnel for BOTH Busy arms in
        // `drive` (the classified `PaneActivity::Busy` and the capture-error-treated-as-Busy
        // one), so both reset here.
        self.reset_idle_gate();
        if let Some(since) = self.busy_since {
            if now - since >= DEFAULT_STALL_BUSY_S as i64 {
                // Wedged: escalate a human-dismissable Stuck (the I1 silent-stall +
                // bad-`--resume` closure). No `Held` event is recorded here — the escalation
                // itself is recorded as `Stuck` by `park_stuck`.
                return self.park_stuck(
                    now,
                    base,
                    format!(
                        "agent-loop session has been busy with no progress for {}s — it may be \
                         wedged (or resuming a stale conversation); close it, or answer to keep \
                         it going",
                        now - since
                    ),
                );
            }
        } else {
            // First Busy observation opens the stall window.
            self.busy_since = Some(now);
        }
        let until = now + BUSY_RECHECK_S;
        // The HELD decision rides onto the ledger's autopilot feed, coalesced by `reason`
        // so a run of identical rechecks is one "held ×N" line, not one per sweep.
        self.persist_run(
            base,
            now,
            JobRun::Monitoring { until },
            Some(AutopilotEventKind::Held(reason)),
        )?;
        Ok(JobTick::Monitoring { until })
    }

    /// The disposer-ONLY fast-path for a NOT-yet-due `Monitoring{until}` whose marker revision
    /// advanced, so a mid-cadence `Blocked`/`Monitoring` bump parks or escalates within ONE
    /// sweep. It NEVER nudges: the daemon sweeps every 500ms, so reaching the heartbeat here
    /// would collapse the cadence. A `None` from `observe_marker` returns the CURRENT parked
    /// cadence; a mid-write marker's short recheck is returned as-is.
    pub(super) fn drive_marker_only(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
        config: &Config,
        until: Epoch,
    ) -> Result<JobTick> {
        // Human present: DEFER, consuming NO state — and crucially do NOT record
        // `last_marker_stamp`. `observe_marker` short-circuits on an unchanged revision BEFORE
        // parsing, so recording it here would mark a mid-cadence `Blocked` bump "seen" and
        // DROP it after the human detaches. The cost is re-probing on each 500ms sweep while
        // attached, which the due path already does.
        if self.human_present(driver, now) {
            // Pause the wall-clock window exactly as `drive`'s defer gate does: a long human
            // attachment reached ONLY through this fast-path would otherwise leave
            // `window_start` running and trip a spurious 24h `Stuck`.
            if self.window_start.is_some() {
                self.window_start = Some(now);
            }
            // AND THE REPORT-DEBT CREDIT, for the same parity: this gate returns too, so without
            // it an attach observed only on marker-only sweeps was charged to the agent.
            self.human_present_since.get_or_insert(now);
            // Not a stall, and earlier Idle observations are void (parity with `drive`).
            self.busy_since = None;
            self.reset_idle_gate();
            // Like `drive`'s defer gate, do NOT re-baseline `turns_at_nudge` — see the note there.
            return Ok(JobTick::Monitoring { until });
        }
        // Ensure the session is alive; a JUST-relaunched session applies cold-start grace
        // exactly like the due path (never read a marker a still-booting agent hasn't
        // written yet).
        match self.ensure_session(driver, now, base)? {
            EnsureOutcome::JustLaunched => {
                return Ok(JobTick::Monitoring {
                    until: now + LAUNCH_GRACE_S,
                });
            }
            EnsureOutcome::AlreadyUp => {}
        }
        // Bounded-runtime backstop, as on the due path: this fast-path is the ONLY thing that
        // runs for a session whose agent keeps self-scheduling naps, so leaving the budget out
        // here made `max_wall_clock_s` unenforceable. An escalation is not a nudge and parks
        // `Blocked`, so the cadence guard this function exists for is untouched. Deliberately
        // NO dead-pane probe: this path never reads the pane, and the 500ms sweep makes an
        // extra subprocess the storm this function was written to avoid.
        if let Some(tick) = self.budget_backstop(now, base)? {
            return Ok(tick);
        }
        // Dispose ONLY. `Some(tick)` is a real disposer decision, returned as-is. `None`
        // (Working / auto-flow / duplicate) does NOT classify, nudge or re-park: read the
        // `until` back from `self.run`, which an auto-flow disposition may have re-parked.
        match self.observe_marker(driver, now, base, config)? {
            Some(tick) => Ok(tick),
            None => {
                let until = if let JobRun::Monitoring { until: current } = self.run {
                    current
                } else {
                    until
                };
                Ok(JobTick::Monitoring { until })
            }
        }
    }

    /// Whether a human is chatting this conversation (`chat_lock`) or attached to the
    /// persistent loop session (`has_clients`) right now — the nudge-defer gate. Both
    /// fail safe toward "present" (defer) so a probe error never nudges into a pane
    /// someone is typing in.
    pub(super) fn human_present(&self, driver: &dyn Driver, now: Epoch) -> bool {
        crate::chat_lock::is_active(&self.paths, now)
            || driver.has_clients(&self.loop_session()).unwrap_or(true)
    }

    /// Probe [`Driver::pane_dead`] and, when the pane is CONFIRMED dead, escalate honestly
    /// instead of typing into a corpse. `Some(tick)` when dead, else `None`.
    ///
    /// A dead pane is misclassified in BOTH directions without this: with `remain-on-exit on`
    /// tmux leaves the last frame the process painted — usually a bare `❯` — so
    /// [`tmux::classify_pane`] says Idle and the heartbeat nudges an exited process forever;
    /// and an EMPTY capture falls to the conservative Busy default, re-parking until
    /// [`DEFAULT_STALL_BUSY_S`] fires a misleading "busy with no progress" `Stuck`.
    ///
    /// Fail-safe: a probe error reads as "not dead", so the harness never escalates on a
    /// guess. Deliberately does NOT kill and relaunch — `has-session` is TRUE for a corpse,
    /// and a pane that died on startup would relaunch-die in a loop — so this is surfaced as
    /// [`StopKind::Capability`], always-`Hard`, which no tier can auto-flow.
    pub(super) fn dead_pane_escalation(
        &mut self,
        driver: &dyn Driver,
        now: Epoch,
        base: &AgentLoopState,
    ) -> Result<Option<JobTick>> {
        let session = self.loop_session();
        if !driver.pane_dead(&session).unwrap_or(false) {
            return Ok(None);
        }
        // Not a stall: close the stall window and void any armed Idle observations of the
        // (now dead) pane, exactly as `park_dialog` does for its own escalation.
        self.busy_since = None;
        self.reset_idle_gate();
        let reason = format!(
            "the agent process in this session's pane has EXITED — {session} is still there \
             but its pane is dead, so there is nothing left to nudge (the pane still shows \
             the last prompt it painted, which is why this is not \"idle\"). Close the \
             session, or attach and restart the agent in it"
        );
        let mut next = base.clone();
        next.finish_turn_without_report(now, crate::job::TurnNoReportReason::TerminalUnavailable);
        Ok(Some(self.park_stuck_kind(
            now,
            &next,
            StopKind::Capability,
            reason,
        )?))
    }
}

/// ONE STYLED CAPTURE, CLASSIFIED AND DIAGNOSED TOGETHER.
///
/// `tmux::styled_activity` captured the frame and threw it away — so every non-idle hold could only
/// call itself `Busy`, and that helper is now GONE because discarding the frame was its only job
/// — including an IDLE pane holding the human's own unsent text, which the send
/// gate maps to `Busy` so a nudge cannot type over it. The feed then told that human "agent
/// working" about a session doing nothing.
///
/// `Draft` ONLY WHEN THE PANE IS NOT EXECUTING. A streaming Claude with queued text also satisfies
/// `claude_draft_in_box`, so the draft predicate alone would label a working agent "your unsent
/// draft" — the exact mirror of the bug this fixes. Raised by `pmtui-codex`, which also found that
/// the first cut of this only reached the NUDGE path while `drive` and `stops` hardcoded `Busy`
/// ahead of it; all three now read the same frame.
///
/// The PLAIN capture stays the only thing fingerprinted: `pane_progress_recheck` compares that
/// against later plain captures, and a spurious difference reads as progress and resets the stall
/// clock. → `docs/decisions.md`, "an unsent draft is not an agent working".
pub(super) fn styled_hold(driver: &dyn Driver, session: &str) -> (PaneActivity, HoldReason) {
    let styled = driver.capture_tail_styled(session, 40).ok();
    // A capture error still classifies Busy, exactly as the removed `styled_activity` did.
    let activity = styled
        .as_deref()
        .map_or(PaneActivity::Busy, crate::tmux::classify_pane_styled);
    // DIALOG FIRST, in the SAME ORDER `classify_pane_styled` uses: dialog, then the underlying
    // activity, then an idle box holding a draft. `pmtui-codex` linked this library and fed it a
    // boxed dialog drawn in ordinary foreground rather than dim — `dialog=true, send=Busy,
    // executing=false, draft=true`, which is exactly the triple that yielded `Draft`. So a dialog
    // visible at the final nudge recheck, or when `stops` retries an answer, displayed "your unsent
    // draft". Typing was still blocked, so this was a wrong LABEL rather than a wrong action, and
    // the ordering is the fix: a dialog is a question waiting for a human, not a draft and not work.
    let reason = match styled.as_deref() {
        Some(styled)
            if crate::tmux::classify_dialog(&crate::tmux::unstyled(styled)).is_none()
                && !crate::tmux::pane_is_executing(styled)
                && crate::tmux::claude_draft_in_box(styled) =>
        {
            HoldReason::Draft
        }
        _ => HoldReason::Busy,
    };
    (activity, reason)
}
