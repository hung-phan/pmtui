---
id: TASK-149
title: 2026-12-20 — the worker skill names the kinds that reach a human
status: Done
assignee: []
created_date: '2027-01-02T11:03:28Z'
labels:
  - journal
dependencies: []
ordinal: 149000
workflow_history:
  - at: '2027-01-02T11:03:28Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `skills/pmtui-worker/SKILL.md` names the five kinds that reach the human
(`publish`, `merge`, `confirm_done`, `stuck`, `capability`) and the three a decider answers under
Autopilot (`ambiguity`, `expert_needed`, `worker_stuck`), and states that `risk_class` does not move a
stop between them. `src/skills/tests/worker_protocol.rs` pins both lists to
`policy::effective_risk_kind`.

**Why** — I HIT THIS MYSELF, WHICH IS HOW IT WAS FOUND. I asked the human for a product decision,
said in the same message that only they could make it, and labelled the stop `ambiguity` /
`medium`. That kind floors at Medium, Medium auto-flows under Autopilot, and the supervisor resolved
the question against the goal without the human. The skill told me to "choose a human-owned `kind`"
and listed none, so I picked the word that sounded like uncertainty and silenced my own escalation.
`risk_class: "hard"` would not have helped: `decide_kind` routes ordinary worker uncertainty to the
decider under Autopilot even when the worker labels it Hard.

**Evidence** — 5 `worker_protocol` tests and 33 `skills` tests pass. Mutation-verified: removing the
five kind names from the heading reddens the new test. The ASD-STE100 linter reports nothing in the
added text; the one hard finding in that file (`terminate` against `stop`, line 193) predates this
change.

**Follow-ups** — the `advice_queue` path stays filed: the supervisor's resolution was to keep
automatic decisions fast and accept the extra prompt. The missing end-to-end batch test is still
open and is next.
<!-- SECTION:FINAL_SUMMARY:END -->
