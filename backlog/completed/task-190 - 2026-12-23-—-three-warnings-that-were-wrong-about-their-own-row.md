---
id: TASK-190
title: 2026-12-23 — three warnings that were wrong about their own row
status: Done
assignee: []
created_date: '2027-01-02T11:04:09Z'
labels:
  - journal
dependencies: []
ordinal: 190000
workflow_history:
  - at: '2027-01-02T11:04:10Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The tail of the same batch. Each of these told a human something untrue and asked them to act on it.

**What changed**

- `src/state/turn_signal.rs` — `turn_signal_health` now needs a RATIO as well as the absolute
  `TURN_SIGNAL_LAG_MAX`: `TURN_SIGNAL_SHORTFALL_NUM/DEN` (1/5). A long session is judged on its
  rate, a short one keeps the floor.
- `src/doctor/checks.rs` — `inspect_turn_signal` takes the expected `Engine` and PASSES on codex,
  carrying BOTH counts and telling an absent signal from an unreadable one: "(1 fired, 40 reports)",
  "(none yet, 7 reports)", "(unreadable: …, N reports)".
- `src/job_engine/drive.rs` — the `Partial` stop reports its two counts instead of naming a cause,
  and is only attributed to the hook when `turns <= turn_count_at_nudge`.
- `src/bin/pmtui/keys.rs`, `bindings.rs` — in `Normal` mode `Esc` clears a non-empty status and
  quits only with nothing to dismiss. `q` is unchanged.

**Why** — `turn_signal_health` called the repository's own 661/668 fixture `Partial`, and
`drive.rs:591-594, 628-632` then said "pmd misses most turn ends … restart the session" at 98.95%
present. `pmd doctor` warned about a codex row's turn signal, which the engine owns and pmd cannot
repair. And a remote row's `e`/`w` refusal opens no overlay, so the next `Esc` quit the dashboard.

**Evidence**

- 0 of 5 real codex sessions missed their conversation id (laptop, codex `0.179.0.1081`, pmtui at
  `11667c3`): each wrote a UUID matching that run's newest rollout thread, `turn-complete` 1 byte,
  5/5. So the codex signal is not broken on a fresh first turn — it is simply not pmd's to warn
  about. The same runs found the "Hooks need review" dialog returns on EVERY launch and that its
  option 3 does NOT stop pmtui's own notify hook.
- The same 0/5 RETIRES the backlog row "a missed notify loses the conversation id, and the next
  launch starts a NEW conversation" (`src/worker/launch.rs:722`). Its fix was blocked on exactly this
  measurement, and the measurement says the path does not fail on a fresh first turn. Not covered:
  resumed sessions, long or tool-using turns, and Autopilot under pmd.
- The `Esc` bug was reproduced twice from the laptop's dashboard against this devbox: `e` on a
  remote row, 0 overlays open, one `Esc` exits. The laptop picked the general status rule over a
  dismissable overlay, on the grounds that an overlay would also capture `Enter`.
- Mutations killed: removing the ratio fails `a_long_session_missing_one_percent_of_its_turns_is_healthy`;
  removing the absolute floor fails three older tests; removing the codex arm fails
  `a_codex_rows_turn_signal_is_advisory_rather_than_a_warning`.

**Reviewed by `pmtui-codex`, which refuted three of my own claims before this landed.** It read the
working tree and reported: the ratio did NOT make the `drive.rs` wording honest (80/100 still said
"misses most turn ends"), so the SENTENCE changed too — the stop now reports both counts and says
the agent may be mid-task, with a test that asserts "misses most" is gone. The codex doctor pass had
thrown away its denominator (`unwrap_or(0)` made 1-of-40 and 1-of-1 read alike, and a metadata error
read as zero), so it now carries both counts and tells absent from unreadable, with two more tests.
And it reproduced a genuinely invisible `Esc` in real tmux at 80x7 — better evidence than the narrow
keybar I had reasoned to — while correcting my mechanism: staleness is consulted only in
`keybar_layout`'s non-`Normal` arm, so it is not involved.

Then it refuted a FOURTH claim, this one defending the first fix. I argued a
`turn_count_at_nudge` gate would be dead code and declined to add it; codex traced the reachable path
(`report_debt_backstop` at `drive.rs:406` returns before the byte is read at `:423`, so the ceiling
fires with `turn_finished_since_nudge()` true) and pointed out that the repo's own intermittent-hook
test is in exactly that state. My replacement wording therefore said "pmd saw no turn end" about a
session whose signal had just grown from 0 to 1. The gate is in, the wording says "none since pmd
last nudged it", and the test is split three ways — a before-nudge control, an after-nudge
counterexample, and an absent baseline — with both mutation directions killed.

**Follow-ups** — the windowed-count instrument for `turn_signal_health` is still the better one and
is not built; it needs per-report history `AgentLoopState` does not keep. 20% is an explicitly chosen
lifetime advisory threshold, uncalibrated as a detector of a present failure: from 1000/1000 with no
further bytes, 1000/1250 is the first `Partial`, and if the outstanding wake produced no report
either, neither counter advances and that crossing never comes. `Esc` dismissal is not scoped to the
status the frame displayed. The every-launch codex hooks dialog is recorded and NOT fixed: answering
it automatically is a trust decision the design forbids. The 0/5 covers fresh first turns only.

---
<!-- SECTION:FINAL_SUMMARY:END -->
