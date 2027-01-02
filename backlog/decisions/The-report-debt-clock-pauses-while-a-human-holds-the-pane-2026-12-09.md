---
id: decision-136
title: The report-debt clock pauses while a human holds the pane (2026-12-09)
date: '2027-01-02T10:56:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Session state lifecycle" group in `docs/decisions.md`.

- **Decision** — `report_debt_backstop` subtracts `AgentLoopState::human_held_for`, banked when a
  human detaches and keyed to the `nudged_at` it was earned against (`credited_nudge`).
- **Why** — it was the ONE harness clock the human-present gate did not pause, so an attach longer
  than `REPORT_DEBT_CEILING_S` produced a false "the agent has not reported in Ns" Stuck on the
  FIRST sweep after the human left: the dashboard accusing an agent of silence while a person sat
  in its pane.
- **NOT by re-stamping `nudged_at`**, which is the obvious fix and is wrong: pmd owns that field,
  and `predates_what_we_told_it` would then read a report the agent wrote DURING the attach as
  predating the nudge.
- **PER EPISODE, or it disables the backstop instead of pausing it.** `nudged_at` is re-stamped at
  every nudge, so a credit that accumulated over the process's life grew with every attach pmd
  ever saw: a 45-minute morning attach bought the afternoon's silence 45 extra minutes, and on a
  daemon that lives for days the ceiling became unreachable. The first version of this fix did
  exactly that while its own test asserted "paused, not disabled" — the test never crossed a
  second nudge, so it could not see it. Found by review.
- **PERSISTED, because the clock it offsets is.** `nudged_at` survives a restart, so an in-memory
  credit would be lost while its clock kept running and the ceiling would fire EARLY — the same
  false escalation, in the dangerous direction. The first version claimed a restart was "the
  conservative direction", which was backwards.
- **Banked in `tick` BEFORE anything copies the ledger**, not in the gate that observes the
  detach: a tick writes the ledger from its own `base` copy several times, so a mid-tick write of
  this field was simply lost and no credit ever reached disk. Both defer gates stamp the arrival;
  only `tick` banks it.
- **Evidence** — `an_attached_human_does_not_become_the_agents_report_debt` fails on the sweep
  after the detach and still proves the backstop fires afterwards;
  `a_credit_from_one_attach_does_not_pay_for_the_next_debt` re-opens the debt with a fresh
  `nudged_at` and fails if a stale credit postpones it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

