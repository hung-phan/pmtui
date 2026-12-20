//! The marker disposer: what each `WakeReport` state does to the ledger, typed effect
//! enforcement, and the malformed/mid-write cases.

use super::*;
use crate::job::{LedgerSituation, WakeState};

/// The single id in an `Escalated` tick, asserted to start with `prefix`. The minted stop id ends
/// in a UUID (see `marker.rs`), so a test pins the part that is stable and returns the whole id
/// for any later equality against the ledger.
fn escalated_one(out: &JobTick, prefix: &str) -> String {
    match out {
        JobTick::Escalated(ids) if ids.len() == 1 => {
            assert!(
                ids[0].starts_with(prefix),
                "escalated id {:?} does not start with {prefix:?}",
                ids[0]
            );
            ids[0].clone()
        }
        other => panic!("expected one escalated stop, got {other:?}"),
    }
}

#[test]
fn marker_mtime_is_not_cached_when_decider_teardown_fails() {
    let (mut fx, _session) = marker_fx(Tier::Autopilot, |_| {});
    let seq = start_consult(&mut fx);
    let supervisor = sup_session(&fx, seq);
    let previous_revision = fx.sched.last_marker_stamp;
    write_marker(
        &fx,
        r#"{"seq":10,"state":"working","status":"new work","next_step":"continue"}"#,
    );
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(fx.paths.needs_you())
        .unwrap();
    file.set_times(
        std::fs::FileTimes::new()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)),
    )
    .unwrap();
    fx.driver.fail_terminate(&supervisor);
    fx.clock.set(START + SUPERVISOR_POLL_S);

    assert!(fx.sched.tick(&fx.driver, &fx.clock).is_err());
    assert_eq!(fx.sched.last_marker_stamp, previous_revision);

    fx.driver.allow_terminate(&supervisor);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(ledger(&fx).last_marker_seq, 10);
}
use crate::state::RiskClass;

// --- marker disposer (Slice 2) ------------------------------------------

#[test]
fn accepted_marker_bump_confirms_the_conversation_and_clears_the_fallback_gate() {
    // A registry seed adopted this session and left `resume_unconfirmed = true`. The
    // FIRST accepted marker bump proves the agent actually ran a turn on this
    // conversation, so the gate clears — every future relaunch then RESUMES it rather
    // than firing the one-shot create-fallback.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |l| {
        l.resume_unconfirmed = true;
    });
    // A plain progress bump (any accepted state confirms; Working is the common one).
    report_progress(&fx, 1, 5);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(ledger(&fx).last_marker_seq, 1, "the bump was accepted");
    assert!(
        !ledger(&fx).resume_unconfirmed,
        "an accepted bump confirms the cid — the conversation is now proven real"
    );
}

#[test]
fn fresh_blocked_marker_escalates_once_and_does_not_reappend_on_reobservation() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, BLOCKED_HARD);
    // First tick disposes the bump: a hard `publish` escalates on every tier.
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    // THE TAIL IS A UUID, so the id is matched by its stable prefix. The uuid exists because
    // every other component is identical across two machines holding one project name.
    let id = escalated_one(&out, &format!("stop-{SESSION_ID}-0-1-{START}-"));
    let l = ledger(&fx);
    assert_eq!(
        l.run,
        JobRun::Blocked {
            stop_ids: vec![id.clone()],
            since: START
        }
    );
    assert_eq!(l.open_stops.len(), 1);
    assert_eq!(l.open_stops[0].id, id);
    assert_eq!(l.open_stops[0].kind, StopKind::Publish);
    assert_eq!(l.last_marker_seq, 100, "watermark advanced");
    assert!(
        fx.driver.sent_keys().is_empty(),
        "a Blocked park never nudges"
    );
    // A second tick over the SAME file re-emits Escalated (the daemon dedups) via
    // the Blocked arm and does NOT re-append the stop.
    let out2 = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(out2, JobTick::Escalated(vec![id.clone()]));
    assert_eq!(ledger(&fx).open_stops.len(), 1, "stop not re-appended");
    assert!(fx.driver.sent_keys().is_empty());
    assert_eq!(fx.driver.launched().len(), 0, "no relaunch while parked");
}

/// The per-session `config.json` tier as it stands on disk — the dial pmtui's `m` writes and
/// `daemon::entry_tier` reads, so a test asserting on it is asserting on the real switch.
fn tier_on_disk(fx: &Fx) -> Tier {
    state::read_json::<Config>(&fx.sched.paths.config())
        .expect("config readable")
        .autonomy
}

#[test]
fn a_reached_goal_pauses_the_heartbeat_and_keeps_autopilot_on() {
    // The user's design, REVERSING what m36 built here: *"When its mention need me, may be it should
    // not switch to Standard and still keep autopilot. But it will pause the heartbeat. Press a will
    // answer and re-arm the heartbeat again on next tick."*
    //
    // m36 wrote `autonomy = Standard` on a `confirm_done`, reasoning that the dial was already the
    // stop condition. It was the wrong lever: `a` writes `answers.json`, only pmd reads that, and
    // `pmd_drives_row` is false for a Standard row — so the harness raised a question and disabled
    // the key that answers it in the same tick. The park is the pause; the dial is the human's.
    //
    // All four sentences of the requirement are asserted here, in order, because the first three were
    // already true of `JobRun::Blocked` and only the tier write had to go.
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    assert_eq!(tier_on_disk(&fx), Tier::Autopilot, "precondition");
    write_marker(
        &fx,
        r#"{"seq":101,"state":"blocked","status":"5 jokes delivered",
                "stops":[{"kind":"confirm_done","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"medium",
                "question":"jokes.md holds 5 jokes. Confirm and close, or keep adding?",
                "options":["Confirm and close","Keep going"]}]}"#,
    );
    // (a) NOTIFIED ONCE — the human is told, exactly as before.
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));

    // (b) THE DIAL IS UNTOUCHED. This is the reversal, and it is what makes `a` work: pmtui's
    //     `answer_reaches_the_agent` gate is `pmd_drives_row`, so a row whose tier was flipped here
    //     could not be answered from the dashboard at all.
    assert_eq!(
        tier_on_disk(&fx),
        Tier::Autopilot,
        "needing a human must not flip the autonomy dial — that is what made `a` refuse"
    );
    assert!(
        crate::daemon::pmd_drives_row(crate::registry::Mode::AgentLoop, Some(tier_on_disk(&fx))),
        "and the row must still be one pmd drives, or the answer has no deliverer"
    );

    // (c) PARKED, with the claim readable, and the agent's session alive.
    let l = ledger(&fx);
    assert!(matches!(l.run, JobRun::Blocked { .. }), "{:?}", l.run);
    assert_eq!(l.open_stops.len(), 1, "the claim must be readable");
    assert_eq!(
        l.open_stops[0].question.as_deref(),
        Some("jokes.md holds 5 jokes. Confirm and close, or keep adding?")
    );
    assert!(
        fx.driver.is_alive(&sess).unwrap_or(false),
        "parking must not kill the agent's session"
    );

    // (d) THE HEARTBEAT IS PAUSED. Sweeps keep coming (the daemon does not stop calling `tick`), so
    //     the engine itself must not nudge — the regression the user experienced as batch after
    //     batch of jokes. Note this holds with autopilot ON: `Blocked` is the pause, not the dial.
    let typed = fx.driver.sent_keys().len();
    for step in 1..=4 {
        fx.clock.set(START + step * 600);
        let _ = fx.sched.tick(&fx.driver, &fx.clock);
    }
    assert_eq!(
        fx.driver.sent_keys().len(),
        typed,
        "a session waiting on a human must not be nudged: {:?}",
        fx.driver.sent_keys()
    );

    // (e) AND `a` RE-ARMS IT. The answer pmtui writes resumes the heartbeat on the next tick and
    //     reaches the agent — the half that was unreachable while the dial got flipped.
    let id = ledger(&fx).open_stops[0].id.clone();
    let answered_at = START + 4 * 600 + 1;
    state::append_answer(
        &fx.paths,
        &Answer {
            stop_id: id,
            answer: "Keep going".into(),
            note: None,
            answered_by: "user".into(),
            answered_at,
        },
    )
    .unwrap();
    fx.clock.set(answered_at);
    fx.driver.set_tail(&sess, IDLE_PANE);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    let sent = fx.driver.sent_keys();
    assert_eq!(
        sent.len(),
        typed + 1,
        "the answer re-arms exactly one nudge"
    );
    assert!(
        sent[typed].1.contains("Keep going"),
        "and the human's answer reaches the agent: {:?}",
        sent[typed].1
    );
}

#[test]
fn no_stop_kind_ever_writes_the_autonomy_dial() {
    // The dial is the HUMAN's, and since the m36 stand-down was removed no stop kind may write it.
    // Kept as a guard rather than deleted with the feature: writing the tier from the disposer is
    // exactly the mistake that made `a` refuse the question the harness had just raised, and the
    // tempting place to re-introduce it is right here, in the escalate branch.
    //
    // (1) A mid-flight question (`expert_needed`) leaves it ON — turning autopilot off there would
    //     strand a session the human expected to keep running.
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_marker(
        &fx,
        r#"{"seq":101,"state":"blocked","stops":[{"kind":"expert_needed","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"hard",
                "question":"Which formatter?","options":["prettier","dprint"]}]}"#,
    );
    let _ = fx.sched.tick(&fx.driver, &fx.clock);
    assert_eq!(
        tier_on_disk(&fx),
        Tier::Autopilot,
        "a mid-flight question must leave autopilot ON"
    );

    // (2) And a COMPLETION claim (`confirm_done`) leaves it wherever it was — here Standard, which
    //     also proves the disposer is not writing the dial "back" to a value it already holds.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(
        &fx,
        r#"{"seq":101,"state":"blocked","stops":[{"kind":"confirm_done","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"medium",
                "question":"Done?","options":["yes","no"]}]}"#,
    );
    let _ = fx.sched.tick(&fx.driver, &fx.clock);
    assert_eq!(tier_on_disk(&fx), Tier::Standard);
}

#[test]
fn blocked_marker_question_and_options_reach_the_ledger() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |ledger| {
        ledger.start_turn(
            START - 10,
            crate::job::TurnTrigger::Heartbeat {
                pending_context: false,
                marker_recovery: false,
            },
        );
    });
    write_marker(
        &fx,
        r#"{"seq":101,"state":"blocked","stops":[{"kind":"confirm_done","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"medium",
                "question":"  jokes.md holds 5 jokes. Confirm and close, or keep adding?  ",
                "options":["Confirm and close","Keep going","Revise some jokes"]}]}"#,
    );
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let mut persisted = ledger(&fx);
    assert!(matches!(
        persisted.turn_trace.last().map(|turn| &turn.outcome),
        Some(crate::job::TurnOutcome::Reported {
            disposition: crate::job::TurnDisposition::Escalated,
            marker_seq: 101,
            ..
        })
    ));
    let stop = persisted.open_stops.remove(0);
    assert_eq!(
        stop.question.as_deref(),
        Some("jokes.md holds 5 jokes. Confirm and close, or keep adding?"),
        "question persisted verbatim (trimmed)"
    );
    assert_eq!(
        stop.options,
        vec![
            "Confirm and close".to_string(),
            "Keep going".into(),
            "Revise some jokes".into()
        ]
    );
}

#[test]
fn blocked_marker_without_a_question_persists_none() {
    // `StopDraft.question` defaults to "" when the agent omits it; that must land
    // as `None`, so every reader can treat `Some` as "there is text to show".
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(
        &fx,
        r#"{"seq":101,"state":"blocked","stops":[{"kind":"publish","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"low","question":"  "}]}"#,
    );
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let stop = ledger(&fx).open_stops.remove(0);
    assert!(
        stop.question.is_none(),
        "blank question ⇒ None, not Some(\"\")"
    );
    assert!(stop.options.is_empty());
}

#[test]
fn pmd_owned_report_identity_accepts_new_content_after_a_future_worker_seq() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_marker(
        &fx,
        r#"{"seq":1790140600,"state":"monitoring","status":"research complete","next_check_s":300}"#,
    );
    backdate_marker(&fx, 2);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let poisoned = ledger(&fx);
    assert_eq!(poisoned.last_marker_seq, 1_790_140_600);
    assert_eq!(poisoned.report_generation, 1);
    assert!(poisoned.last_marker_revision.is_some());

    let recovered = r#"{"seq":1789845066,"state":"monitoring","status":"full gates passed","next_check_s":300}"#;
    write_marker(&fx, recovered);
    backdate_marker(&fx, 2);
    fx.clock.advance(BUSY_RECHECK_S);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let recovered_state = ledger(&fx);
    assert_eq!(
        recovered_state.report_generation, 2,
        "pmd ordering advances even though the worker's diagnostic seq moved backward"
    );
    assert_eq!(recovered_state.last_marker_seq, 1_789_845_066);
    assert_eq!(
        recovered_state.last_status.as_deref(),
        Some("full gates passed")
    );

    fx.sched.last_marker_stamp = None;
    fx.clock.advance(BUSY_RECHECK_S);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(
        ledger(&fx).report_generation,
        2,
        "persisted file identity prevents replay after a daemon restart loses its file cache"
    );
}

#[test]
fn legacy_future_sequence_poison_recovers_on_the_next_distinct_marker() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |ledger| {
        ledger.last_marker_seq = 1_790_140_600;
        ledger.nudged_at_seq = Some(1_790_140_600);
        ledger.digest.disposed = 437;
        ledger.situation = Some(LedgerSituation {
            state: WakeState::Working,
            status: Some("old accepted report".into()),
            open_stops: Vec::new(),
            seq: 1_790_140_600,
            at: START - 100,
        });
    });
    write_marker(
        &fx,
        r#"{"seq":1789845066,"state":"monitoring","status":"current report","next_check_s":300}"#,
    );
    backdate_marker(&fx, 2);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();

    let state = ledger(&fx);
    assert_eq!(state.last_marker_seq, 1_789_845_066);
    assert_eq!(
        state.report_generation, 438,
        "the first pmd generation continues from the existing disposed-report count"
    );
    assert_eq!(state.digest.disposed, 438);
    assert!(state.last_marker_revision.is_some());
    assert!(!state.awaiting_report());
    assert_eq!(state.nudged_at_report_generation, Some(437));
}

#[test]
fn legacy_equal_worker_seq_with_changed_status_is_not_dropped() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |ledger| {
        ledger.last_marker_seq = 42;
        ledger.digest.disposed = 3;
        ledger.last_status = Some("old status".into());
        ledger.last_plan = Some("old plan".into());
        ledger.situation = Some(LedgerSituation {
            state: WakeState::Working,
            status: Some("old status".into()),
            open_stops: Vec::new(),
            seq: 42,
            at: START - 100,
        });
    });
    write_marker(
        &fx,
        r#"{"seq":42,"state":"working","status":"new status","next_step":"new plan"}"#,
    );
    backdate_marker(&fx, 2);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();

    let state = ledger(&fx);
    assert_eq!(state.report_generation, 4);
    assert_eq!(state.last_status.as_deref(), Some("new status"));
    assert_eq!(state.last_plan.as_deref(), Some("new plan"));
}

#[test]
fn report_generation_not_worker_seq_controls_outstanding_nudge_debt() {
    let mut state = AgentLoopState::fresh(Engine::Codex, Some(300), START);
    state.last_marker_seq = 1_790_140_600;
    state.report_generation = 7;
    state.nudged_at_seq = Some(1_790_140_600);
    state.nudged_at_report_generation = Some(7);
    assert!(state.awaiting_report());

    state.last_marker_seq = 1_789_845_066;
    assert!(
        state.awaiting_report(),
        "a backward audit timestamp cannot clear report debt"
    );
    state.report_generation = 8;
    assert!(
        !state.awaiting_report(),
        "one accepted pmd generation clears the outstanding nudge"
    );
}

#[test]
fn malformed_marker_fresh_is_a_recheck_not_a_stall() {
    // OQ3 hardening: a parse error whose file was JUST written (fresh mtime) is a
    // plausibly-mid-write read → recheck at BUSY_RECHECK_S WITHOUT bumping the stall
    // counter (and without recording the mtime, so it is re-read next tick).
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, "{ not json"); // fresh real mtime
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(
        out,
        JobTick::Monitoring {
            until: START + BUSY_RECHECK_S
        }
    );
    assert_eq!(
        ledger(&fx).continuations,
        0,
        "a fresh (mid-write) malformed marker is not counted"
    );
    assert!(fx.driver.sent_keys().is_empty());
}

#[test]
fn malformed_marker_counts_after_grace_and_stalls_at_threshold() {
    // A settled (not-fresh) malformed marker is counted once per NEW mtime; three
    // (stuck_threshold) counted observations raise a Stuck escalation.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {}); // stuck_threshold = 3
    write_marker(&fx, "{ not json");
    backdate_marker(&fx, 30);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(
        ledger(&fx).continuations,
        1,
        "settled malformed counts once"
    );
    // The SAME file (unchanged mtime) is not double-counted within a sweep.
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(ledger(&fx).continuations, 1, "unchanged mtime is skipped");
    // A NEW settled malformed write counts again → 2.
    write_marker(&fx, "{ still not json");
    backdate_marker(&fx, 20);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(ledger(&fx).continuations, 2);
    // The third counted observation hits stuck_threshold → Stuck / Blocked.
    write_marker(&fx, "{ nope");
    backdate_marker(&fx, 10);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Stuck(_)
    ));
    assert!(matches!(ledger(&fx).run, JobRun::Blocked { .. }));
    assert_eq!(ledger(&fx).continuations, 3);
    assert!(
        fx.driver.sent_keys().is_empty(),
        "a stall parks, never nudges"
    );
}

#[test]
fn monitoring_marker_parks_the_self_scheduled_nap_without_nudging() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |ledger| {
        ledger.start_turn(
            START - 10,
            crate::job::TurnTrigger::Heartbeat {
                pending_context: false,
                marker_recovery: false,
            },
        );
    });
    write_marker(&fx, r#"{"seq":5,"state":"monitoring","next_check_s":900}"#);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(out, JobTick::Monitoring { until: START + 900 });
    let l = ledger(&fx);
    assert_eq!(l.run, JobRun::Monitoring { until: START + 900 });
    assert_eq!(l.continuations, 0);
    assert_eq!(l.last_marker_seq, 5);
    assert!(
        fx.driver.sent_keys().is_empty(),
        "monitoring skips the nudge this tick"
    );
    assert!(matches!(
        l.turn_trace.last().map(|turn| &turn.outcome),
        Some(crate::job::TurnOutcome::Reported {
            disposition: crate::job::TurnDisposition::Monitoring,
            marker_seq: 5,
            ..
        })
    ));
}

#[test]
fn monitoring_marker_clamps_an_over_long_self_scheduled_nap() {
    // `next_check_s` is worker-supplied and was UNBOUNDED: a report of
    // `next_check_s: 999_999_999` parked the session ~31 years out — a silent
    // self-eviction from the fleet no human asked for. It is now clamped to the same
    // ceiling `cadence_s` is held to (`CADENCE_MAX_S`).
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(
        &fx,
        r#"{"seq":6,"state":"monitoring","next_check_s":999999999}"#,
    );
    let max = crate::job_engine::CADENCE_MAX_S as i64;
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(out, JobTick::Monitoring { until: START + max });
    assert_eq!(ledger(&fx).run, JobRun::Monitoring { until: START + max });
}

#[test]
fn monitoring_marker_clamps_a_sub_minute_self_scheduled_nap_to_the_floor() {
    // The OTHER end of the same clamp: `next_check_s: 5` used to park the session ~5s out, so it
    // expired almost immediately, re-nudged, and re-reported the same nap — the sub-minute nudge
    // storm `CADENCE_MIN_S` exists to forbid (the same floor `cadence_s` is held to in
    // `adopt_cadence`). It is now floored, not just ceilinged.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, r#"{"seq":6,"state":"monitoring","next_check_s":5}"#);
    let min = crate::job_engine::CADENCE_MIN_S as i64;
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(out, JobTick::Monitoring { until: START + min });
    assert_eq!(ledger(&fx).run, JobRun::Monitoring { until: START + min });
}

#[test]
fn working_marker_keeps_nudging_on_cadence_and_records_status() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |ledger| {
        ledger.start_turn(
            START - 10,
            crate::job::TurnTrigger::Heartbeat {
                pending_context: false,
                marker_recovery: false,
            },
        );
    });
    write_marker(&fx, r#"{"seq":7,"state":"working","status":"indexing"}"#);
    let out = tick_confirmed(&mut fx);
    assert_eq!(
        out,
        JobTick::Monitoring {
            until: START + BUSY_RECHECK_S + 300
        },
        "working falls through to the heartbeat nudge (once the idle prompt is confirmed)"
    );
    assert_eq!(fx.driver.sent_keys().len(), 1, "working nudges once");
    let l = ledger(&fx);
    assert_eq!(l.last_status.as_deref(), Some("indexing"));
    assert_eq!(l.continuations, 0);
    assert_eq!(l.last_marker_seq, 7);
    assert!(!matches!(l.run, JobRun::Blocked { .. }));
    assert!(matches!(
        l.turn_trace.first().map(|turn| &turn.outcome),
        Some(crate::job::TurnOutcome::Reported {
            disposition: crate::job::TurnDisposition::Working,
            marker_seq: 7,
            ..
        })
    ));
}

#[test]
fn auto_flow_without_a_consultable_question_escalates() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    fx.driver.set_tail(&sess, BUSY_PANE);
    write_marker(
        &fx,
        r#"{"seq":9,"state":"blocked","stops":[{"kind":"ambiguity","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"low"}]}"#,
    );
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(matches!(out, JobTick::Escalated(_)));
    let l = ledger(&fx);
    assert!(matches!(l.run, JobRun::Blocked { .. }));
    assert!(l.pending_context.is_none());
    assert_eq!(l.open_stops[0].kind, StopKind::Capability);
    assert_eq!(l.last_marker_seq, 9);
    assert!(fx.driver.sent_keys().is_empty());
}

#[test]
fn blocked_without_a_stop_parks_stuck() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, r#"{"seq":12,"state":"blocked","stops":[]}"#);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Stuck(_)
    ));
    assert!(matches!(ledger(&fx).run, JobRun::Blocked { .. }));
    assert_eq!(ledger(&fx).last_marker_seq, 12);
}

#[test]
fn answer_past_since_resumes_a_marker_parked_blocked() {
    let (mut fx, sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, BLOCKED_HARD);
    // Park Blocked via the marker.
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let id = ledger(&fx).open_stops[0].id.clone();
    // A human answer at/after `since` (START) resumes via the SURVIVING on_blocked
    // path, nudging the live session with the answer text.
    state::append_answer(
        &fx.paths,
        &Answer {
            stop_id: id,
            answer: "ship it".into(),
            note: None,
            answered_by: "user".into(),
            answered_at: START + 1,
        },
    )
    .unwrap();
    fx.clock.set(START + 1);
    fx.driver.set_tail(&sess, IDLE_PANE);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    let sent = fx.driver.sent_keys();
    assert_eq!(sent.len(), 1, "resume nudges the live session once");
    assert!(sent[0].1.contains("ship it"), "answer fed into the nudge");
    assert!(ledger(&fx).open_stops.is_empty(), "resolved stop cleared");
    assert!(matches!(ledger(&fx).run, JobRun::Monitoring { .. }));
}

#[test]
fn human_present_defers_a_fresh_blocked_marker_until_detach() {
    let (mut fx, sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, BLOCKED_HARD);
    fx.driver.set_clients(&sess, true); // a human is attached RIGHT NOW
    // The human-present gate (before step 2.5) defers: no nudge, no marker dispose.
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert!(fx.driver.sent_keys().is_empty(), "attached ⇒ no nudge");
    assert!(
        !matches!(ledger(&fx).run, JobRun::Blocked { .. }),
        "the marker is not disposed while a human is present"
    );
    // Detach ⇒ the next tick parks the Blocked (the documented one-tick defer).
    fx.driver.set_clients(&sess, false);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    assert!(matches!(ledger(&fx).run, JobRun::Blocked { .. }));
    assert!(fx.driver.sent_keys().is_empty());
}

#[test]
fn a_codex_worker_cannot_name_its_own_conversation() {
    // OQ6 USED to capture this: codex had no harness-pinned id, so the agent was asked to report
    // its own rollout id and pmd believed it. The turn hook now reports that id as a fact, which
    // makes the self-declaration redundant AND dangerous — a worker could name any conversation,
    // including another session's, and `resolve_conversation_id` consults the ledger before the
    // hook file, so the claim would outrank the engine's own answer. Worse, the claim arrived
    // FIRST: the hook was read only at relaunch, so a mid-session report won permanently.
    let fx = setup_with(Tier::Standard, Engine::Codex, Some(300), |l| {
        l.conversation_id = None;
        l.run = JobRun::Monitoring { until: START };
    });
    let sess = tmux::session_name(&fx.sched.project_id, &fx.sched.work_dir);
    fx.driver.set_alive(&sess, true);
    fx.driver.set_tail(&sess, IDLE_PANE);
    let mut fx = fx;
    write_marker(
        &fx,
        r#"{"seq":11,"state":"working","status":"warming up","conversation_id":"0199aaaa-1111-7aaa-8bbb-ccccdddddddd"}"#,
    );
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(
        ledger(&fx).conversation_id,
        None,
        "a codex identity comes from the engine's hook, never from the worker's report"
    );
}

#[test]
fn a_claude_worker_may_still_corroborate_its_conversation_id() {
    // The same path stays open for claude, where it cannot be a claim: the ledger is filled by
    // mint or seed BEFORE any report, so an agent echoing its id corroborates a value pmtui
    // already chose. Pinned here so it is not removed by accident along with the codex case.
    let fx = setup_with(Tier::Standard, Engine::Claude, Some(300), |l| {
        l.conversation_id = None;
        l.run = JobRun::Monitoring { until: START };
    });
    let sess = tmux::session_name(&fx.sched.project_id, &fx.sched.work_dir);
    fx.driver.set_alive(&sess, true);
    fx.driver.set_tail(&sess, IDLE_PANE);
    let mut fx = fx;
    write_marker(
        &fx,
        r#"{"seq":11,"state":"working","status":"warming up","conversation_id":"claude-conv-42"}"#,
    );
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(
        ledger(&fx).conversation_id.as_deref(),
        Some("claude-conv-42")
    );
}

#[test]
fn a_privileged_effect_labelled_low_is_forced_capability_and_never_consulted() {
    // The worker's prose is irrelevant. A privileged effect is a typed policy input,
    // so `expert_needed`/`low` cannot auto-flow it under Autopilot.
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_goal(&fx, "Ship the uploader.");
    write_marker(
        &fx,
        r#"{"seq":9,"state":"blocked","stops":[{"kind":"expert_needed","effect":{"scope":"external","reversibility":"unknown","authority":"privileged"},"risk_class":"low","question":"I need a credential for the S3 bucket — which one?","options":["use mine","use CI's"]}]}"#,
    );
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "a credentials request must reach the human, got {out:?}"
    );
    let l = ledger(&fx);
    assert!(matches!(l.run, JobRun::Blocked { .. }), "{:?}", l.run);
    assert_eq!(l.open_stops.len(), 1);
    assert_eq!(
        l.open_stops[0].kind,
        StopKind::Capability,
        "forced Hard, so NO tier can auto-flow it"
    );
    assert!(
        l.pending_context.is_none(),
        "nothing was approved, so nothing may be queued for the agent: {:?}",
        l.pending_context
    );
    assert_eq!(
        fx.driver.spawn_count(),
        0,
        "the floor must SKIP the consult entirely — the outcome is already decided, so \
         there is no opinion worth buying (and none to be talked out of it by)"
    );
    assert_eq!(l.decider_runs.len(), 1);
    let audit = &l.decider_runs[0];
    assert_eq!(audit.finished_at, Some(START));
    assert_eq!(audit.policy.kind, StopKind::Capability);
    assert_eq!(audit.policy.labelled_risk, crate::state::RiskClass::Low);
    assert_eq!(audit.policy.effective_risk, crate::state::RiskClass::Hard);
    assert_eq!(audit.engine, Engine::Claude);
    assert!(
        matches!(
            &audit.outcome,
            crate::job::DeciderOutcome::Skipped { reason, .. }
                if reason.contains("authority=privileged")
                    && reason.contains("no decider was called")
        ),
        "{:?}",
        audit.outcome
    );
    assert!(
        fx.driver.sent_keys().is_empty(),
        "nothing typed at the agent"
    );
}

#[test]
fn local_effect_does_not_escalate_because_of_words_in_the_question() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    write_goal(&fx, "Choose formatting for the local admin UI.");
    fx.driver.set_tail(&sess, BUSY_PANE);
    write_marker(
        &fx,
        r#"{"seq":9,"state":"blocked","stops":[{
            "kind":"ambiguity",
            "effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},
            "risk_class":"low",
            "question":"Should the local admin UI use tabs or spaces?",
            "options":["tabs","spaces"]
        }]}"#,
    );

    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    let current = ledger(&fx);
    assert!(current.open_stops.is_empty());
    assert_eq!(current.decider_runs.len(), 1);
    assert!(matches!(
        current.decider_runs[0].outcome,
        crate::job::DeciderOutcome::Consulting
    ));
    assert_eq!(fx.driver.spawn_count(), 1);
}

#[test]
fn legacy_stop_without_effect_metadata_reaches_the_goal_aware_decider() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_goal(&fx, "Use the formatter that already fits this repository.");
    write_marker(
        &fx,
        r#"{"seq":9,"state":"blocked","stops":[{
            "kind":"ambiguity",
            "risk_class":"low",
            "question":"Which formatter?",
            "options":["prettier","dprint"]
        }]}"#,
    );

    assert_eq!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring {
            until: START + SUPERVISOR_POLL_S
        }
    );
    let current = ledger(&fx);
    assert!(current.open_stops.is_empty());
    assert_eq!(fx.driver.spawn_count(), 1);
    assert_eq!(current.decider_runs.len(), 1);
    assert!(matches!(
        current.decider_runs[0].outcome,
        crate::job::DeciderOutcome::Consulting
    ));
    let prompt = consult_argv(&fx, 1).last().cloned().unwrap_or_default();
    assert!(
        prompt.contains("scope=unknown, reversibility=unknown, authority=unknown"),
        "{prompt}"
    );
}

#[test]
fn worker_labelled_hard_ordinary_decision_still_reaches_the_goal_aware_decider() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_goal(
        &fx,
        "Use the formatter already established by the repository.",
    );
    write_marker(
        &fx,
        r#"{"seq":9,"state":"blocked","stops":[{
            "kind":"ambiguity",
            "effect":{"scope":"unknown","reversibility":"unknown","authority":"ordinary"},
            "risk_class":"hard",
            "question":"Which formatter?",
            "options":["prettier","dprint"]
        }]}"#,
    );

    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Monitoring { .. }
    ));
    assert_eq!(fx.driver.spawn_count(), 1);
    let current = ledger(&fx);
    assert!(current.open_stops.is_empty());
    assert!(matches!(
        current.decider_runs[0].outcome,
        crate::job::DeciderOutcome::Consulting
    ));
    assert_eq!(
        current.decider_runs[0].policy.labelled_risk,
        RiskClass::Hard,
        "the audit preserves the worker's caution even though it does not force escalation"
    );
}

#[test]
fn a_typed_external_irreversible_effect_escalates_on_both_tiers() {
    // Routing is independent of prose and tier: the typed external/irreversible effect
    // forces `Capability`, and Capability is Hard everywhere.
    for tier in [Tier::Autopilot, Tier::Standard] {
        let (mut fx, _sess) = marker_fx(tier, |_| {});
        write_goal(&fx, "Get the release out.");
        write_marker(
            &fx,
            r#"{"seq":9,"state":"blocked","stops":[{"kind":"ambiguity","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"low","question":"Ready?","options":["deploy now","wait"]}]}"#,
        );
        let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        assert!(matches!(out, JobTick::Escalated(_)), "{tier:?}: {out:?}");
        assert_eq!(
            ledger(&fx).open_stops[0].kind,
            StopKind::Capability,
            "{tier:?}"
        );
        assert_eq!(fx.driver.spawn_count(), 0, "{tier:?}");
    }
}

#[test]
fn an_escalating_stop_never_reaches_the_supervisor() {
    // `decide_kind` => Escalate. The consult exists only to fill in the CONTENT of an
    // approval, so with nothing approved there is nothing to consult about.
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_goal(&fx, "Ship it.");
    write_marker(&fx, BLOCKED_HARD); // publish/low -> forced Hard by policy, not by the floor
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(matches!(out, JobTick::Escalated(_)), "got {out:?}");
    assert_eq!(
        fx.driver.spawn_count(),
        0,
        "an escalation must not spend a consult"
    );
}

#[test]
fn dispose_records_reported_and_escalated_on_the_autopilot_feed() {
    // The marker disposer is the source of most feed entries. A `working` report lands as
    // `Reported` carrying the agent's own status; a `blocked` one lands as `Escalated`
    // carrying the question the human must answer.
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_marker(
        &fx,
        r#"{"seq":7,"state":"working","status":"indexing src/"}"#,
    );
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        ledger(&fx).events.iter().any(|e| matches!(
            &e.kind,
            job::AutopilotEventKind::Reported(Some(s)) if s == "indexing src/"
        )),
        "a working report is on the feed with its status: {:?}",
        ledger(&fx).events
    );
    // A typed external/irreversible effect forces escalation, recorded verbatim.
    // On a FRESH session, so the single marker is unambiguously the one disposed (writing a
    // second marker into the same fx risks a coarse-granularity mtime collision that makes
    // `observe_marker` short-circuit — a test artifact, not the behaviour under test).
    let (mut fx2, _sess2) = marker_fx(Tier::Autopilot, |_| {});
    write_marker(
        &fx2,
        r#"{"seq":8,"state":"blocked","stops":[{"kind":"ambiguity","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"medium",
            "question":"deploy to production now?","options":["yes","no"]}]}"#,
    );
    fx2.sched.tick(&fx2.driver, &fx2.clock).unwrap();
    assert!(
        ledger(&fx2).events.iter().any(|e| matches!(
            &e.kind,
            job::AutopilotEventKind::Escalated(Some(q)) if q == "deploy to production now?"
        )),
        "a blocked report is on the feed as an escalation with its question: {:?}",
        ledger(&fx2).events
    );
}

#[test]
fn next_step_is_mirrored_and_kept_when_a_later_report_omits_it() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_s| {});
    // First report carries a next_step.
    write_marker(
        &fx,
        r#"{"state":"working","seq":10,"status":"a","next_step":"wire the alert"}"#,
    );
    backdate_marker(&fx, 3);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(ledger(&fx).last_plan.as_deref(), Some("wire the alert"));
    // Second report omits next_step -> the prior plan is KEPT, not cleared.
    write_marker(&fx, r#"{"state":"working","seq":11,"status":"b"}"#);
    backdate_marker(&fx, 2);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(ledger(&fx).last_plan.as_deref(), Some("wire the alert"));
    assert_eq!(ledger(&fx).last_status.as_deref(), Some("b"));
    // Third report PRESENTS next_step but EMPTY ("") -> present-but-empty is not an
    // instruction to forget: the "last NON-EMPTY, kept-prior when omitted" contract
    // means an empty string must NOT clobber the plan the agent last stated.
    write_marker(
        &fx,
        r#"{"state":"working","seq":12,"status":"c","next_step":""}"#,
    );
    backdate_marker(&fx, 1);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(
        ledger(&fx).last_plan.as_deref(),
        Some("wire the alert"),
        "an empty next_step must leave the prior plan intact, not clear it"
    );
    assert_eq!(ledger(&fx).last_status.as_deref(), Some("c"));
}

// --- Milestone B: the decider-lane ledger ------------------------------------

#[test]
fn digest_counters_are_monotonic_and_never_double_count() {
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    // Bump 1: a working report.
    report_progress(&fx, 7, 3);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(ledger(&fx).digest.disposed, 1);
    assert_eq!(ledger(&fx).digest.working, 1);
    // Bump 2: another working report (distinct, older-backdated mtime so it is re-observed).
    report_progress(&fx, 8, 2);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(
        ledger(&fx).digest.disposed,
        2,
        "each accepted bump counts once"
    );
    // A deliberate identical rewrite is a new wake even though its semantic hash is unchanged:
    // atomic revision metadata distinguishes it from replaying the same file after restart.
    report_progress(&fx, 8, 1);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(
        ledger(&fx).digest.disposed,
        3,
        "an identical atomic rewrite is still a newly reported wake"
    );
    fx.sched.last_marker_stamp = None;
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(
        ledger(&fx).digest.disposed,
        3,
        "re-reading the exact same revision after restart is not a fourth report"
    );
    // Exactly one raw.jsonl line per DISPOSED bump.
    let raw = std::fs::read_to_string(fx.sched.paths.raw_jsonl()).unwrap();
    assert_eq!(
        raw.lines().count(),
        3,
        "one raw line per accepted bump: {raw:?}"
    );
}

#[test]
fn consult_path_bumps_disposed_but_not_autoflow_before_a_verdict() {
    // CRITICAL-1: the auto-flow+supervisor sub-path returns Ok(Some(tick)) before the
    // arm-local save; the real save is spawn_advice's `parked = next.clone()`. The seam
    // bumps `disposed`/`situation` and emits the raw line on `next` BEFORE the branch, so
    // the clone carries them. Pre-fix this path recorded nothing.
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |ledger| {
        ledger.start_turn(
            START - 10,
            job::TurnTrigger::Heartbeat {
                pending_context: false,
                marker_recovery: false,
            },
        );
    });
    let _seq = start_consult(&mut fx); // spawns a real consult over AUTOFLOW_ASKS (seq 9)
    let l = ledger(&fx);
    assert_eq!(
        l.digest.disposed, 1,
        "the auto-flow accepted bump counts once"
    );
    assert_eq!(
        l.digest.auto_flow, 0,
        "eligibility and consult spawn are not approval"
    );
    assert!(matches!(
        l.turn_trace.last().map(|turn| &turn.outcome),
        Some(job::TurnOutcome::Reported {
            disposition: job::TurnDisposition::Reviewing,
            ..
        })
    ));
    let raw = std::fs::read_to_string(fx.sched.paths.raw_jsonl()).unwrap();
    assert_eq!(raw.lines().count(), 1);
    assert!(
        raw.contains("\"seq\":9"),
        "the raw line carries the disposed report: {raw}"
    );
}

#[test]
fn blocked_no_stop_park_bumps_disposed_and_records_stalled() {
    // CRITICAL-2: a blocked report with no routable stop escalates via park_stuck, which
    // never reaches the four arms — but it DOES pass the top-of-dispose seam.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |ledger| {
        ledger.start_turn(
            START - 10,
            job::TurnTrigger::Heartbeat {
                pending_context: false,
                marker_recovery: false,
            },
        );
    });
    write_marker(&fx, r#"{"seq":12,"state":"blocked","stops":[]}"#);
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Stuck(_)
    ));
    let l = ledger(&fx);
    assert_eq!(l.digest.disposed, 1, "the park is an accepted bump");
    assert_eq!(l.digest.stalled, 1);
    assert!(matches!(
        l.turn_trace.last().map(|turn| &turn.outcome),
        Some(job::TurnOutcome::Reported {
            disposition: job::TurnDisposition::Stalled,
            ..
        })
    ));
    assert!(
        l.decisions
            .iter()
            .any(|d| d.kind == job::DecisionKind::Stalled && d.seq == Some(12)),
        "a Stalled decision is recorded with the accepted seq: {:?}",
        l.decisions
    );
    let md = std::fs::read_to_string(fx.sched.paths.decisions()).unwrap();
    assert!(
        md.contains("pmd stalled:"),
        "the stall is source-attributed: {md}"
    );
}

#[test]
fn situation_reflects_the_last_disposed_report_even_on_the_park_path() {
    // A working bump: situation mirrors the report's state/status/seq.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, r#"{"seq":7,"state":"working","status":"indexing"}"#);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let sit = ledger(&fx)
        .situation
        .expect("situation set on a working bump");
    assert_eq!(sit.state, job::WakeState::Working);
    assert_eq!(sit.seq, 7);
    assert_eq!(sit.status.as_deref(), Some("indexing"));
    // The blocked-NO-STOP park path (Missing-3): situation must NOT go stale even though
    // this path skips every arm and parks via park_stuck. Guaranteed by the seam.
    let (mut fx2, _s2) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx2, r#"{"seq":12,"state":"blocked","stops":[]}"#);
    assert!(matches!(
        fx2.sched.tick(&fx2.driver, &fx2.clock).unwrap(),
        JobTick::Stuck(_)
    ));
    let sit2 = ledger(&fx2)
        .situation
        .expect("situation set on the park path");
    assert_eq!(sit2.state, job::WakeState::Blocked);
    assert_eq!(sit2.seq, 12);
}

#[test]
fn decisions_md_is_sparse_and_source_attributed() {
    // Working → NOT notable: no decisions.md line (raw.jsonl only).
    let (mut fxw, _sw) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fxw, r#"{"seq":7,"state":"working","status":"indexing"}"#);
    fxw.sched.tick(&fxw.driver, &fxw.clock).unwrap();
    let mdw = std::fs::read_to_string(fxw.sched.paths.decisions()).unwrap_or_default();
    assert!(
        !mdw.contains("pmd "),
        "a working decision is raw-only, never on decisions.md: {mdw:?}"
    );
    // Blocked-escalating (hard publish) → notable: a `pmd escalated:` line appears.
    let (mut fxb, _sb) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fxb, BLOCKED_HARD);
    assert!(matches!(
        fxb.sched.tick(&fxb.driver, &fxb.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let mdb = std::fs::read_to_string(fxb.sched.paths.decisions()).unwrap();
    assert!(
        mdb.contains("pmd escalated:"),
        "escalation is attributed: {mdb}"
    );
    // AutoFlow (consultable) → ABSENT from decisions.md but PRESENT in raw.jsonl.
    let (mut fxa, _sa) = marker_fx(Tier::Autopilot, |_| {});
    let _seq = start_consult(&mut fxa);
    let mda = std::fs::read_to_string(fxa.sched.paths.decisions()).unwrap_or_default();
    assert!(!mda.contains("auto_flow"), "auto-flow is raw-only: {mda:?}");
    let rawa = std::fs::read_to_string(fxa.sched.paths.raw_jsonl()).unwrap();
    assert!(
        rawa.contains("\"seq\":9"),
        "auto-flow IS in raw.jsonl: {rawa}"
    );
}

#[test]
fn side_file_error_never_fails_the_state_json_write() {
    // Make raw.jsonl a DIRECTORY so the append open() fails (EISDIR). The dispose must
    // still succeed: the side-file failure is logged and swallowed.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    std::fs::create_dir_all(fx.sched.paths.raw_jsonl()).unwrap();
    write_marker(&fx, r#"{"seq":7,"state":"working","status":"x"}"#);
    // tick() must NOT error (unwrap proves it) despite the raw.jsonl append failing.
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let l = ledger(&fx);
    assert_eq!(l.last_marker_seq, 7, "the operational ledger still saved");
    assert_eq!(
        l.digest.disposed, 1,
        "dispose ran; only the side file failed"
    );
}

#[test]
fn raw_jsonl_rotates_past_the_ceiling() {
    // A tiny injected ceiling forces a rotation between two short lines: the second append
    // sees the file at/over the ceiling, renames it to `.1`, then writes into a fresh file.
    let (fx, _sess) = marker_fx(Tier::Standard, |_| {});
    fx.sched.append_raw("line-1", 4).unwrap();
    fx.sched.append_raw("line-2", 4).unwrap();
    let raw = std::fs::read_to_string(fx.sched.paths.raw_jsonl()).unwrap();
    let rotated = std::fs::read_to_string(fx.sched.paths.raw_jsonl_rotated()).unwrap();
    assert!(
        raw.contains("line-2") && !raw.contains("line-1"),
        "raw holds only the newest"
    );
    assert!(
        rotated.contains("line-1"),
        "the ceiling rotated the old generation to .1"
    );
}

// --- FO-1 plan-staleness streak (Milestone D) --------------------------------

/// Drive ONE `working` bump carrying `status` + `next_step` on an idle pane, one cadence
/// later; returns the tick. Plain tick (not `tick_confirmed`), so it works whether the
/// disposition arms/monitors (below threshold) or escalates (at threshold).
fn dispose_plan(
    fx: &mut Fx,
    sess: &str,
    seq: u64,
    status: &str,
    next_step: &str,
    age_s: u64,
) -> JobTick {
    write_marker(
        fx,
        &format!(
            r#"{{"seq":{seq},"state":"working","status":"{status}","next_step":"{next_step}"}}"#
        ),
    );
    backdate_marker(fx, age_s);
    fx.driver.set_tail(sess, IDLE_PANE);
    fx.clock.advance(300 + BUSY_RECHECK_S);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap()
}

#[test]
fn restated_plan_bumps_dedicated_streak_not_continuations() {
    // Seed the prior status+plan so the FIRST bump below is already a repeat.
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |l| {
        l.last_status = Some("indexing".into());
        l.last_plan = Some("wire the alert".into());
    });
    for seq in 1..=3u64 {
        dispose_plan(&mut fx, &sess, seq, "indexing", "wire the alert", 10 - seq);
    }
    let l = ledger(&fx);
    assert_eq!(
        l.stale_plan_streak, 3,
        "three identical restatements => streak 3"
    );
    // A DEDICATED counter: a stream of VALID bumps never touches the malformed-marker
    // stall counter `continuations`.
    assert_eq!(l.continuations, 0, "valid bumps never touch continuations");
}

#[test]
fn changing_the_plan_resets_the_streak() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |l| {
        l.last_status = Some("indexing".into());
        l.last_plan = Some("wire the alert".into());
    });
    for seq in 1..=2u64 {
        dispose_plan(&mut fx, &sess, seq, "indexing", "wire the alert", 10 - seq);
    }
    assert_eq!(ledger(&fx).stale_plan_streak, 2);
    // A DIFFERENT next_step resets the streak to 0.
    dispose_plan(&mut fx, &sess, 3, "indexing", "NOW something else", 2);
    assert_eq!(
        ledger(&fx).stale_plan_streak,
        0,
        "a changed plan resets the streak"
    );
}

#[test]
fn a_terse_bump_neither_bumps_nor_resets() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |l| {
        l.last_status = Some("indexing".into());
        l.last_plan = Some("wire the alert".into());
        l.stale_plan_streak = 2; // pre-seed a streak
    });
    // A TERSE bump (no next_step) — exactly what `report_progress` writes.
    write_marker(&fx, r#"{"seq":1,"state":"working","status":"indexing"}"#);
    backdate_marker(&fx, 4);
    fx.driver.set_tail(&sess, IDLE_PANE);
    fx.clock.advance(300 + BUSY_RECHECK_S);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let l = ledger(&fx);
    assert_eq!(
        l.stale_plan_streak, 2,
        "a terse bump leaves the streak UNTOUCHED"
    );
    assert_eq!(
        l.last_plan.as_deref(),
        Some("wire the alert"),
        "keep-prior preserves the plan"
    );
}

#[test]
fn same_plan_but_changed_status_does_not_accrue() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |l| {
        l.last_status = Some("step 0".into());
        l.last_plan = Some("wire the alert".into());
    });
    // Same next_step, MOVING status each bump — a healthy long grind.
    for seq in 1..=4u64 {
        dispose_plan(
            &mut fx,
            &sess,
            seq,
            &format!("step {seq}"),
            "wire the alert",
            10 - seq,
        );
    }
    assert_eq!(
        ledger(&fx).stale_plan_streak,
        0,
        "a moving status keeps the streak at 0 (BOTH fields must match)"
    );
}

use super::super::marker::DEFAULT_STALE_PLAN_STALL;

#[test]
fn repeated_plan_past_threshold_escalates_worker_stuck() {
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |l| {
        l.last_status = Some("indexing".into());
        l.last_plan = Some("wire the alert".into());
    });
    let t2 = DEFAULT_STALE_PLAN_STALL as u64;
    // Drive to ONE below the threshold: every tick still Monitors, streak just under T2.
    for seq in 1..t2 {
        let tick = dispose_plan(
            &mut fx,
            &sess,
            seq,
            "indexing",
            "wire the alert",
            (t2 + 2 - seq) * 2,
        );
        assert!(
            matches!(tick, JobTick::Monitoring { .. }),
            "pre-threshold monitors: {tick:?}"
        );
    }
    assert_eq!(
        ledger(&fx).stale_plan_streak,
        DEFAULT_STALE_PLAN_STALL - 1,
        "one below T2"
    );
    // The threshold bump escalates — it is the COUNT that triggers, not this bump's content.
    let tick = dispose_plan(&mut fx, &sess, t2, "indexing", "wire the alert", 2);
    assert!(
        matches!(tick, JobTick::Stuck(_)),
        "reaching T2 escalates: {tick:?}"
    );
    let l = ledger(&fx);
    assert!(
        matches!(l.run, JobRun::Blocked { .. }),
        "escalation parks Blocked"
    );
    assert_eq!(l.open_stops.len(), 1);
    assert_eq!(
        l.open_stops[0].kind,
        StopKind::WorkerStuck,
        "the honest 'alive but not advancing' kind"
    );
}

#[test]
fn monitoring_state_plan_staleness_also_escalates() {
    // The threshold check is PRE-MATCH, so a self-napping Monitoring agent restating the
    // same plan escalates too — not only the Working arm.
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |l| {
        l.last_status = Some("polling".into());
        l.last_plan = Some("poll the queue".into());
    });
    let t2 = DEFAULT_STALE_PLAN_STALL as u64;
    let mut last = JobTick::WaitingForIntake;
    for seq in 1..=t2 {
        write_marker(
            &fx,
            &format!(
                r#"{{"seq":{seq},"state":"monitoring","status":"polling","next_step":"poll the queue","next_check_s":120}}"#
            ),
        );
        backdate_marker(&fx, (t2 + 2 - seq) * 2);
        fx.driver.set_tail(&sess, IDLE_PANE);
        fx.clock.advance(300 + BUSY_RECHECK_S);
        last = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    }
    assert!(
        matches!(last, JobTick::Stuck(_)),
        "a stale plan across monitoring reports escalates: {last:?}"
    );
    assert!(matches!(ledger(&fx).run, JobRun::Blocked { .. }));
}

// --- audit fixes (2026-08-21): silent-loss regressions ----------------------

#[test]
fn a_blocked_marker_with_an_unknown_field_is_recovered_and_still_escalates() {
    // A blocked publish escalation carrying a typo'd/extra key fails the strict
    // deny_unknown_fields parse. The recovery parse must strip the stray key and PRESERVE the
    // escalation — not silently downgrade it to a lenient `working` continuation.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(
        &fx,
        r#"{"seq":100,"state":"blocked","status":"ready to ship","next_step":"await sign-off","stops":[{"kind":"publish","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"low","question":"ship it?"}],"stauts_typo":"oops"}"#,
    );
    backdate_marker(&fx, 5); // settle past the mid-write grace ⇒ the Err path is reached
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "the unknown field is stripped and the escalation preserved: {out:?}"
    );
    let l = ledger(&fx);
    assert!(
        matches!(l.run, JobRun::Blocked { .. }),
        "parked Blocked, not downgraded: {:?}",
        l.run
    );
    assert_eq!(l.open_stops[0].kind, StopKind::Publish);
    assert_eq!(
        l.last_marker_seq, 100,
        "the recovered bump advanced the watermark"
    );
    // The other real fields survived the strip too (proves the recovery keeps known keys).
    assert_eq!(l.last_status.as_deref(), Some("ready to ship"));
    assert_eq!(l.last_plan.as_deref(), Some("await sign-off"));
}

#[test]
fn a_genuinely_malformed_marker_still_downgrades_not_escalates() {
    // The recovery is not a free pass: invalid JSON fails the lenient parse too and downgrades
    // to a lenient working re-park — so genuine drift/corruption still surfaces.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |_| {});
    write_marker(&fx, r#"{"seq":100,"state":"blocked", THIS IS NOT JSON"#);
    backdate_marker(&fx, 5);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Monitoring { .. }),
        "unparseable ⇒ lenient working re-park: {out:?}"
    );
    assert!(
        !matches!(ledger(&fx).run, JobRun::Blocked { .. }),
        "garbage never escalates"
    );
}

#[test]
fn a_terse_marker_bump_keeps_the_prior_status() {
    // A state-only bump with no `status` must KEEP the prior status (symmetric with last_plan),
    // not wipe the dashboard chip + nudge echo to None.
    let (mut fx, _sess) = marker_fx(Tier::Standard, |l| {
        l.last_status = Some("driving the E2E thread".into());
        l.last_marker_seq = 10;
    });
    write_marker(&fx, r#"{"seq":11,"state":"working"}"#);
    backdate_marker(&fx, 5);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let l = ledger(&fx);
    assert_eq!(l.last_marker_seq, 11, "the bump was accepted");
    assert_eq!(
        l.last_status.as_deref(),
        Some("driving the E2E thread"),
        "a terse bump keeps the prior status — it does not wipe it to None"
    );
}

#[test]
fn a_mixed_report_escalates_only_the_human_owned_stop_and_queues_the_ordinary_one() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    write_marker(
        &fx,
        r#"{"seq":100,"state":"blocked","stops":[
            {"kind":"publish","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"low","question":"ship it?"},
            {"kind":"ambiguity","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"low","question":"tabs or spaces?","options":["tabs","spaces"]}
        ]}"#,
    );
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    let esc_ids = vec![escalated_one(
        &out,
        &format!("stop-{SESSION_ID}-0-1-{START}-"),
    )];
    assert_eq!(
        out,
        JobTick::Escalated(esc_ids),
        "only the explicitly human-owned action should escalate"
    );
    let l = ledger(&fx);
    assert!(matches!(l.run, JobRun::Blocked { .. }));
    assert_eq!(l.open_stops.len(), 1);
    assert_eq!(
        l.open_stops[0].kind,
        StopKind::Publish,
        "the publish stop (a force-escalate kind) is what parks"
    );
    assert_eq!(l.advice_queue.len(), 1);
    assert_eq!(l.advice_queue[0].draft.kind, StopKind::Ambiguity);
    assert!(l.pending_context.is_none());
    assert_eq!(l.decider_runs.len(), 1);
}

#[test]
fn an_oversized_decision_batch_bounds_the_queue_and_audits_only_the_overflow() {
    let (mut fx, _sess) = marker_fx(Tier::Autopilot, |_| {});
    let stops = (0..=crate::job::ADVICE_QUEUE_MAX)
        .map(|index| {
            serde_json::json!({
                "kind": "ambiguity",
                "risk_class": "low",
                "question": format!("Decision {index}?"),
                "options": ["yes", "no"]
            })
        })
        .collect::<Vec<_>>();
    write_marker(
        &fx,
        &serde_json::json!({
            "seq": 100,
            "state": "blocked",
            "stops": stops
        })
        .to_string(),
    );

    let JobTick::Escalated(ids) = fx.sched.tick(&fx.driver, &fx.clock).unwrap() else {
        panic!("the overflow decision should reach the human");
    };
    assert_eq!(ids.len(), 1);
    let current = ledger(&fx);
    assert_eq!(current.advice_queue.len(), crate::job::ADVICE_QUEUE_MAX);
    assert_eq!(current.open_stops.len(), 1);
    assert_eq!(current.decider_runs.len(), 1);
    assert!(matches!(
        &current.decider_runs[0].outcome,
        crate::job::DeciderOutcome::Skipped { reason, .. }
            if reason.contains("bounded 8-decision review queue")
    ));
}

// Moved out of `job_engine/marker.rs`, beside the rest of the disposer's tests.
use super::super::marker::WAKEREPORT_FIELDS;
use crate::job::WakeReport;

#[test]
fn wakereport_fields_list_matches_the_struct() {
    // Compile-forced awareness: adding a WakeReport field breaks THIS construction, and the
    // key-set assertion then forces updating WAKEREPORT_FIELDS — else the new field would be
    // silently stripped on the lenient recovery path.
    let full = WakeReport {
        state: WakeState::Working,
        seq: 1,
        stops: vec![],
        next_check_s: Some(1),
        cadence_s: Some(1),
        status: Some("s".into()),
        next_step: Some("n".into()),
        conversation_id: Some("c".into()),
    };
    let val = serde_json::to_value(&full).unwrap();
    let mut keys: Vec<String> = val
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.to_string())
        .collect();
    keys.sort();
    let mut known: Vec<String> = WAKEREPORT_FIELDS.iter().map(|s| s.to_string()).collect();
    known.sort();
    assert_eq!(
        keys, known,
        "WAKEREPORT_FIELDS drifted from WakeReport's fields"
    );
}

/// THE SAME QUESTION IS NEVER ASKED TWICE BECAUSE THE ANSWER HAS NOT BEEN TYPED YET.
///
/// Measured on a live session: two decisions were answered at 15:51:29 and 15:51:35 while the pane
/// was BUSY, so no nudge could be typed; the agent's next marker landed at 15:51:36 re-stating both,
/// the dashboard escalated them again, and the human answered the same two questions a second time
/// (`answers.json` held two generations of byte-identical answers). The first nudge went out at
/// 15:53:01.
///
/// A report written before a nudge delivered the answer cannot know about it, so its decisions are
/// not news. That report defers instead of escalating.
#[test]
fn a_report_written_before_an_answer_was_delivered_does_not_re_ask_the_human() {
    // An external/irreversible effect escalates on every tier and spends no consult, which is what
    // makes this about the re-ask and not about the decider.
    const ASKS: &str = r#"{"seq":101,"state":"blocked","stops":[{"kind":"ambiguity","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"low",
            "question":"Bump ray-cuda too?","options":["yes","no"]}]}"#;
    // REWORDED, as the real agent reworded it — which is why matching the question text cannot work.
    const ASKS_AGAIN: &str = r#"{"seq":102,"state":"blocked","stops":[{"kind":"ambiguity","effect":{"scope":"external","reversibility":"irreversible","authority":"ordinary"},"risk_class":"low",
            "question":"Ray v1.5.2 is a patch rebuild; bump ray-cuda too?","options":["yes","no"]}]}"#;

    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    // BUSY: that is what stops the nudge, and it is the normal state of an agent that has been
    // working while nobody was watching.
    fx.driver.set_tail(&sess, BUSY_PANE);

    write_marker(&fx, ASKS);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(matches!(out, JobTick::Escalated(_)), "got {out:?}");
    let stop_id = ledger(&fx).open_stops[0].id.clone();

    // The human answers. The pane is busy, so the answer parks and is NOT delivered.
    let now = START + 1;
    fx.clock.set(now);
    push_answer(&fx, &stop_id, None, now);
    let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        fx.driver.sent_keys().is_empty(),
        "premise: a busy pane is never typed into, so the answer is still owed"
    );
    let owed = ledger(&fx).pending_context.clone().unwrap_or_default();
    assert!(owed.contains("answered"), "premise: it parked: {owed:?}");

    // The agent, still mid-turn and still uninformed, re-raises the same decision in new words.
    fx.clock.set(now + 1);
    write_marker(&fx, ASKS_AGAIN);
    backdate_marker(&fx, 1);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();

    assert!(
        !matches!(out, JobTick::Escalated(_)),
        "a question whose answer is already parked must not be asked again: {out:?}"
    );
    assert!(
        ledger(&fx).open_stops.is_empty(),
        "and nothing is parked for the human to answer: {:?}",
        ledger(&fx).open_stops
    );
    let still_owed = ledger(&fx).pending_context.clone().unwrap_or_default();
    assert_eq!(still_owed, owed, "the owed answer is untouched");

    // Once the pane frees and the answer is delivered, a later report escalates normally again: the
    // deferral is about ONE uninformed report, not a permanent gag.
    fx.driver.set_tail(&sess, IDLE_PANE);
    let mut step = 2;
    while step < 12 && ledger(&fx).pending_context.is_some() {
        fx.clock.set(now + step);
        let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        step += 1;
    }
    assert!(
        !fx.driver.sent_keys().is_empty(),
        "the nudge carrying the answer went out once the pane was idle"
    );
    assert!(
        ledger(&fx).pending_context.is_none(),
        "and the park cleared with it"
    );

    fx.clock.set(now + 60);
    write_marker(&fx, &ASKS_AGAIN.replace("\"seq\":102", "\"seq\":103"));
    backdate_marker(&fx, 1);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "an informed report still reaches the human: {out:?}"
    );
}

/// A QUESTION ALREADY ANSWERED IS NOT ASKED AGAIN — and a different one still is.
///
/// Measured on the live `start-up` session, AFTER the event-order guard above shipped:
///
/// ```text
/// 02:04:31 answered   the human's answer is recorded
/// 02:04:31 nudged     the pane was idle, so it went out at once
/// 02:04:32 escalated  a report disposed here, re-asking the same decision
/// 02:04:36 answered   the human answers the same question a SECOND time
/// ```
///
/// The report disposed at 02:04:32 carried `seq` 1792718800 — the agent wrote it at 01:26:40, 38
/// minutes before the answer existed. `on_blocked` never observes a marker, so while the row was
/// parked the agent kept working and its report sat unread; the answer unparked the row and the next
/// tick disposed the backlog. A `Nudged` event had landed by then, so "the newest of {answered,
/// nudged} is an answer" read FALSE and it escalated.
///
/// Both escalations were byte-identical (331 characters, the same three options), which is what
/// makes equality the right test here: a report that predates the nudge was written once and never
/// revised, unlike the live agent above that rewords what it re-raises.
#[test]
fn a_question_already_answered_is_not_re_asked_from_a_report_that_predates_the_nudge() {
    const Q: &str = "Widen the instance-type cap for the packing T2?";
    let blocked = |seq: u64, question: &str| {
        serde_json::json!({
            "seq": seq,
            "state": "blocked",
            "stops": [{
                "kind": "ambiguity",
                "effect": {"scope": "external", "reversibility": "irreversible", "authority": "ordinary"},
                "risk_class": "low",
                "question": question,
                "options": ["widen", "skip"],
            }]
        })
        .to_string()
    };

    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    fx.driver.set_tail(&sess, IDLE_PANE);

    write_marker(&fx, &blocked(201, Q));
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(matches!(out, JobTick::Escalated(_)), "got {out:?}");
    let stop_id = ledger(&fx).open_stops[0].id.clone();

    // The human answers, and the pane is IDLE — so the nudge goes out at once, as at 02:04:31.
    // That is what made the event-order clause read "already told".
    let answered_at = START + 1;
    fx.clock.set(answered_at);
    push_answer(&fx, &stop_id, None, answered_at);
    let mut nudged = None;
    for step in 1..12 {
        fx.clock.set(answered_at + step);
        let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        if let Some(at) = ledger(&fx).nudged_at {
            nudged = Some(at);
            break;
        }
    }
    let nudged_at = nudged.expect("an idle pane takes the nudge");
    assert!(
        ledger(&fx)
            .events
            .iter()
            .rev()
            .find(|e| matches!(
                e.kind,
                job::AutopilotEventKind::Answered(_) | job::AutopilotEventKind::Nudged
            ))
            .is_some_and(|e| matches!(e.kind, job::AutopilotEventKind::Nudged)),
        "premise: Nudged is the newest of the pair, which is why the other clause misses this"
    );

    // THE BACKLOG: written while parked, before the nudge could reach it, re-stating the decision
    // the human has now answered.
    fx.clock.set(nudged_at + 1);
    write_marker(&fx, &blocked(202, Q));
    set_marker_mtime(&fx, nudged_at - 60);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        !matches!(out, JobTick::Escalated(_)),
        "a question already answered must not be asked again: {out:?}"
    );
    assert!(
        ledger(&fx).open_stops.is_empty(),
        "and nothing is parked for them to answer twice: {:?}",
        ledger(&fx).open_stops
    );

    // A DIFFERENT QUESTION IS NEWS WHENEVER IT WAS WRITTEN. Same stale report age, a decision the
    // human has never seen: it reaches them on this tick rather than waiting for the agent.
    fx.clock.set(nudged_at + 30);
    write_marker(
        &fx,
        &blocked(203, "Drop the packing T2 from the suite entirely?"),
    );
    set_marker_mtime(&fx, nudged_at - 60);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "an unseen question must still reach the human: {out:?}"
    );
    let open = ledger(&fx).open_stops;
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(
        open[0].question.as_deref(),
        Some("Drop the packing T2 from the suite entirely?"),
        "and it is the NEW question, not the answered one"
    );
}

/// A PRIVILEGED REQUEST IS NOT THE ORDINARY ONE THAT WAS ANSWERED. Routing reduces several drafts
/// to one `StopKind`, so by the time a stop exists the typed effect is gone — a review measured an
/// answered ORDINARY publish suppressing a new PRIVILEGED publish of the same wording, context and
/// choices. The identity is therefore taken from the DRAFT, while `authority` still differs.
#[test]
fn a_privileged_request_is_not_the_ordinary_one_that_was_answered() {
    const Q: &str = "Publish the packing T2 results?";
    let stop = |authority: &str| {
        serde_json::json!({"kind": "ambiguity", "risk_class": "low", "question": Q,
            "context_ref": "result", "options": ["publish", "skip"],
            "effect": {"scope": "external", "reversibility": "irreversible", "authority": authority}})
    };
    let body = |seq: u64, authority: &str| {
        serde_json::json!({"seq": seq, "state": "blocked", "stops": [stop(authority)]}).to_string()
    };

    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    fx.driver.set_tail(&sess, IDLE_PANE);
    write_marker(&fx, &body(601, "ordinary"));
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let answered = ledger(&fx).open_stops[0].id.clone();
    let answered_at = START + 1;
    fx.clock.set(answered_at);
    push_answer(&fx, &answered, None, answered_at);
    let mut nudged = None;
    for step in 1..12 {
        fx.clock.set(answered_at + step);
        let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        if let Some(at) = ledger(&fx).nudged_at {
            nudged = Some(at);
            break;
        }
    }
    let nudged_at = nudged.expect("an idle pane takes the nudge");

    // Same question, same context, same choices — but it now asks for PRIVILEGED authority.
    fx.clock.set(nudged_at + 1);
    write_marker(&fx, &body(602, "privileged"));
    set_marker_mtime(&fx, nudged_at - 60);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "a privileged request must reach the human even after the ordinary one was answered: {out:?}"
    );
}

/// AN UNIDENTIFIED RECORD IS NOT EVIDENCE. A record written before `asked` existed, and a synthetic
/// capability stop whose question comes from a PANE, cannot establish that the choices, the context,
/// the kind and the effect agree. Comparing their `summary` instead was measured to suppress a new
/// request three different ways, including `None == None` matching a blank question against an
/// options-only one. Such a record now suppresses nothing.
#[test]
fn a_record_without_a_decision_identity_suppresses_nothing() {
    const FIRST: &str = "Widen the instance-type cap for the packing T2?";
    const Q: &str = "Publish the packing T2 results?";
    let body = |seq: u64, question: &str| {
        serde_json::json!({"seq": seq, "state": "blocked", "stops": [
            {"kind": "ambiguity", "risk_class": "low", "question": question,
             "context_ref": "result", "options": ["publish", "skip"],
             "effect": {"scope": "external", "reversibility": "irreversible", "authority": "ordinary"}}
        ]})
        .to_string()
    };

    // A real cycle first, so `nudged_at` exists and the stale-report filter actually runs.
    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    fx.driver.set_tail(&sess, IDLE_PANE);
    write_marker(&fx, &body(700, FIRST));
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let first_id = ledger(&fx).open_stops[0].id.clone();
    let answered_at = START + 1;
    fx.clock.set(answered_at);
    push_answer(&fx, &first_id, None, answered_at);
    let mut nudged = None;
    for step in 1..12 {
        fx.clock.set(answered_at + step);
        let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        if let Some(at) = ledger(&fx).nudged_at {
            nudged = Some(at);
            break;
        }
    }
    let nudged_at = nudged.expect("an idle pane takes the nudge");

    // A LEGACY-SHAPED answered row for Q: a summary, a stop id, and NO `asked` identity.
    let mut seeded = ledger(&fx);
    seeded.decisions.push(job::DecisionRecord::at(
        START,
        Some(699),
        job::DecisionKind::Escalated,
        Some(Q.to_string()),
        vec!["stop-legacy-0".into()],
    ));
    job::save(&fx.paths, &seeded).unwrap();
    push_answer(&fx, "stop-legacy-0", None, START);
    assert!(
        ledger(&fx)
            .decisions
            .iter()
            .any(|d| d.asked.is_empty() && d.summary.as_deref() == Some(Q)),
        "premise: an answered history row that identifies nothing"
    );

    fx.clock.set(nudged_at + 1);
    write_marker(&fx, &body(701, Q));
    set_marker_mtime(&fx, nudged_at - 60);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "an unidentified history row must not suppress a request: {out:?}"
    );
}

/// THE SAME WORDING IS NOT THE SAME REQUEST. Matching a repeat on question TEXT was measured to
/// HIDE A NEW DECISION: a review re-sent question B with a different `context_ref` and different
/// options — staging versus production — and the stale-report filter dropped it, leaving
/// `open_stops` empty and the run `Monitoring`, so a request nobody had answered never reached the
/// human. Losing a decision is worse than repeating one. The identity is the question, the options,
/// the context and the kind together.
#[test]
fn the_same_question_against_a_different_context_is_a_new_decision() {
    const A: &str = "Widen the instance-type cap for the packing T2?";
    const B: &str = "Publish the packing T2 results?";
    let stop = |q: &str, ctx: &str, opt: &str| {
        serde_json::json!({"kind": "ambiguity", "risk_class": "low", "question": q,
            "context_ref": ctx, "options": [opt, "skip"],
            "effect": {"scope": "external", "reversibility": "irreversible", "authority": "ordinary"}})
    };
    let body = |seq: u64, stops: serde_json::Value| {
        serde_json::json!({"seq": seq, "state": "blocked", "stops": stops}).to_string()
    };

    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    fx.driver.set_tail(&sess, IDLE_PANE);
    write_marker(
        &fx,
        &body(
            501,
            serde_json::json!([
                stop(A, "staging-result", "widen"),
                stop(B, "staging-result", "publish staging")
            ]),
        ),
    );
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let ids: Vec<String> = ledger(&fx)
        .open_stops
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert_eq!(ids.len(), 2, "premise: both parked in ONE batch");

    let answered_at = START + 1;
    fx.clock.set(answered_at);
    push_answer(&fx, &ids[0], None, answered_at);
    push_answer(&fx, &ids[1], None, answered_at);
    let mut nudged = None;
    for step in 1..12 {
        fx.clock.set(answered_at + step);
        let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        if let Some(at) = ledger(&fx).nudged_at {
            nudged = Some(at);
            break;
        }
    }
    let nudged_at = nudged.expect("an idle pane takes the nudge");

    // The SAME wording, but for production and offering a different action. Nobody has answered
    // THIS, so it is news however stale the report that carries it.
    fx.clock.set(nudged_at + 1);
    write_marker(
        &fx,
        &body(
            502,
            serde_json::json!([stop(B, "prod-result", "publish production")]),
        ),
    );
    set_marker_mtime(&fx, nudged_at - 60);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        matches!(out, JobTick::Escalated(_)),
        "a different request must still reach the human: {out:?}"
    );
    assert!(
        ledger(&fx)
            .open_stops
            .iter()
            .any(|s| s.context_ref.as_deref() == Some("prod-result")),
        "and it must be parked for them to answer: {:?}",
        ledger(&fx).open_stops
    );
}

/// THE GROUP TEST WAS BLIND TO A SECOND QUESTION. `DecisionRecord.summary` holds only the FIRST
/// escalated question, so a report re-asking the SECOND one matched nothing and was escalated again,
/// which is the "same context, asked twice" the human reported. `questions` now pairs with
/// `stop_ids` by index. → `docs/decisions.md`, "a repeat is recognised per question, not per group".
#[test]
fn a_re_asked_second_question_is_recognised_as_the_repeat_it_is() {
    const A: &str = "Widen the instance-type cap for the packing T2?";
    const B: &str = "Publish the packing T2 results to the shared bucket?";
    let two = |seq: u64| {
        serde_json::json!({
            "seq": seq,
            "state": "blocked",
            "stops": [
                {"kind": "ambiguity", "risk_class": "low", "question": A, "options": ["widen", "skip"],
                 "effect": {"scope": "external", "reversibility": "irreversible", "authority": "ordinary"}},
                {"kind": "ambiguity", "risk_class": "low", "question": B, "options": ["publish", "skip"],
                 "effect": {"scope": "external", "reversibility": "irreversible", "authority": "ordinary"}},
            ]
        })
        .to_string()
    };
    let only_b = |seq: u64| {
        serde_json::json!({
            "seq": seq,
            "state": "blocked",
            "stops": [{"kind": "ambiguity", "risk_class": "low", "question": B, "options": ["publish", "skip"],
                 "effect": {"scope": "external", "reversibility": "irreversible", "authority": "ordinary"}}]
        })
        .to_string()
    };

    let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
    fx.driver.set_tail(&sess, IDLE_PANE);
    write_marker(&fx, &two(301));
    assert!(matches!(
        fx.sched.tick(&fx.driver, &fx.clock).unwrap(),
        JobTick::Escalated(_)
    ));
    let ids: Vec<String> = ledger(&fx)
        .open_stops
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert_eq!(ids.len(), 2, "premise: both decisions parked in ONE batch");

    // BOTH answered, so the batch completes and the nudge carries both answers.
    let answered_at = START + 1;
    fx.clock.set(answered_at);
    push_answer(&fx, &ids[0], None, answered_at);
    push_answer(&fx, &ids[1], None, answered_at);
    let mut nudged = None;
    for step in 1..12 {
        fx.clock.set(answered_at + step);
        let _ = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        if let Some(at) = ledger(&fx).nudged_at {
            nudged = Some(at);
            break;
        }
    }
    let nudged_at = nudged.expect("an idle pane takes the nudge");

    // The backlog re-states the SECOND decision only — the one `summary` never recorded.
    fx.clock.set(nudged_at + 1);
    write_marker(&fx, &only_b(302));
    set_marker_mtime(&fx, nudged_at - 60);
    let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert!(
        !matches!(out, JobTick::Escalated(_)),
        "a second question already answered must not be asked again: {out:?}"
    );
    assert!(
        ledger(&fx).open_stops.is_empty(),
        "and nothing is parked: {:?}",
        ledger(&fx).open_stops
    );
}

/// AN OVER-SIZED MARKER READS AS ABSENT, rather than into memory in full. The marker is
/// WORKER-AUTHORED, like `checkpoint.json`, which has had this bound by name all along; this read
/// had neither a cap nor an `is_file` check. A worker that reports again is nudged normally, so
/// "absent" is a state this loop already handles. Found by a repo-wide review.
#[test]
fn an_oversized_marker_is_ignored_rather_than_read_whole() {
    let (mut fx, _session) = marker_fx(Tier::Autopilot, |_| {});
    // A VALID report, then padding past the bound inside its own `status` — so the only reason to
    // ignore it is its SIZE, not its shape.
    let padding = "p".repeat(crate::job_engine::marker::MARKER_MAX_BYTES as usize);
    write_marker(
        &fx,
        &format!(r#"{{"seq":11,"state":"working","status":"{padding}","next_step":"go"}}"#),
    );

    fx.clock.set(START + 1);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_ne!(
        ledger(&fx).last_marker_seq,
        11,
        "an over-sized marker must not be adopted"
    );

    // AND A MARKER UNDER THE BOUND STILL LANDS, so the guard is a bound and not a wall.
    write_marker(
        &fx,
        r#"{"seq":12,"state":"working","status":"small","next_step":"go"}"#,
    );
    fx.clock.set(START + 2);
    fx.sched.tick(&fx.driver, &fx.clock).unwrap();
    assert_eq!(ledger(&fx).last_marker_seq, 12);
}

/// AND A FIFO IN ITS PLACE IS IGNORED RATHER THAN WAITED ON. This is the case the guard exists
/// for: `O_RDONLY` on a named pipe blocks in the OPEN until a writer appears — measured on this
/// machine, `timeout 2 head -c1 fifo` exits 124 — so a plain `File::open` wedges pmd's sweep
/// thread and every session it drives stops. `state::open_unblocking` passes `O_NONBLOCK`, which
/// is what makes the regular-file test below reachable at all.
///
/// THE FIRST CUT OF THIS TEST USED A DIRECTORY, which `is_file` catches without the opener ever
/// being the question — so it passed while the hang it claimed to pin was untouched. Found by
/// review. This test HANGS rather than fails if the opener regresses, which is the honest signal:
/// a wedged sweep is what the product would do.
#[test]
fn a_fifo_in_place_of_the_marker_is_ignored_rather_than_waited_on() {
    let (mut fx, _session) = marker_fx(Tier::Autopilot, |_| {});
    let path = fx.paths.needs_you();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    let status = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("mkfifo runs");
    assert!(status.success(), "mkfifo {}", path.display());

    fx.clock.set(START + 1);
    let out = fx.sched.tick(&fx.driver, &fx.clock);
    assert!(
        out.is_ok(),
        "a FIFO is not a report and not an error: {out:?}"
    );
    assert_eq!(ledger(&fx).last_marker_seq, 0);

    // AND THE FAST PATH TOO: `marker_revision` runs every 500 ms sweep and opens the same file.
    assert!(
        !fx.sched.marker_revision_advanced(),
        "the 500 ms probe must not treat an unopenable marker as a new revision"
    );
}

/// AND A MARKER THAT IS NOT A REGULAR FILE IS IGNORED. A FIFO in its place makes an unbounded
/// `read_to_end` block for ever, which stops pmd sweeping EVERY session it drives — the same
/// hazard the outbox collector names ("a FIFO hangs `read_to_string` forever").
#[test]
fn a_marker_that_is_not_a_regular_file_is_ignored() {
    let (mut fx, _session) = marker_fx(Tier::Autopilot, |_| {});
    let path = fx.paths.needs_you();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    // A DIRECTORY stands in for the FIFO: same predicate, and no risk of hanging this test if the
    // guard is ever removed.
    std::fs::create_dir(&path).unwrap();

    fx.clock.set(START + 1);
    let out = fx.sched.tick(&fx.driver, &fx.clock);
    assert!(
        out.is_ok(),
        "a marker that is not a regular file is not an error, just not a report: {out:?}"
    );
    assert_eq!(ledger(&fx).last_marker_seq, 0);
}

/// A HARD LABEL MUST NOT CANCEL A HUMAN-OWNED EFFECT. The promotion to `Capability` was guarded on
/// `labelled_effective != Hard`, so one draft routed two opposite ways on its label alone: an
/// `ambiguity` carrying a `requires_human()` effect escalated when labelled `low`, and AUTO-FLOWED
/// when labelled `hard`. A worker marking its strongest concern therefore reached the human LESS
/// often. Found by a peer review of the skill text that described this routing.
#[test]
fn a_hard_label_does_not_cancel_a_human_owned_effect() {
    let draft = |risk: &str| {
        serde_json::json!({
            "seq": 1,
            "state": "blocked",
            "stops": [{
                "kind": "ambiguity",
                "risk_class": risk,
                "question": "Rotate the production key?",
                "options": ["rotate", "skip"],
                // requires_human(): privileged authority on an irreversible external action.
                "effect": {"scope": "external", "reversibility": "irreversible",
                           "authority": "privileged"},
            }]
        })
        .to_string()
    };

    for risk in ["low", "medium", "hard"] {
        let (mut fx, sess) = marker_fx(Tier::Autopilot, |_| {});
        fx.driver.set_tail(&sess, IDLE_PANE);
        write_marker(&fx, &draft(risk));
        let out = fx.sched.tick(&fx.driver, &fx.clock).unwrap();
        assert!(
            matches!(out, JobTick::Escalated(_)),
            "a human-owned effect must escalate when labelled {risk:?}, got {out:?}"
        );
        let parked = ledger(&fx);
        assert_eq!(
            parked.open_stops.len(),
            1,
            "exactly the one decision is parked when labelled {risk:?}"
        );
        assert_eq!(
            parked.open_stops[0].kind,
            crate::pmstate::StopKind::Capability,
            "the typed effect promotes the kind when labelled {risk:?}, whatever the label says"
        );
    }
}
