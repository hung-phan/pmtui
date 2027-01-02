---
id: decision-199
title: 2026-12-20 — the worker skill names the kinds that reach a human
date: '2027-01-02T10:57:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `skills/pmtui-worker/SKILL.md` names both groups: `publish`, `merge`,
  `confirm_done`, `stuck` and `capability` reach the human at every tier, and `ambiguity`,
  `expert_needed` and `worker_stuck` are answered by a decider under Autopilot. It also says that
  `risk_class` does NOT move a stop between the groups.
  `the_skill_names_the_kinds_that_reach_a_human_and_the_kinds_that_do_not` pins the text to
  `policy::effective_risk_kind` so the two cannot drift.
- **Why** — MEASURED ON THIS PROJECT, BY THIS AGENT. A worker asked its human for a product decision
  it had itself called human-only in the same message, and labelled the stop `ambiguity` with
  `risk_class: "medium"`. `effective_risk_kind` floors that kind at `Medium`, and `decide_kind`
  routes Medium to the decider under Autopilot, so the supervisor resolved it and the human never
  saw the question. The skill said "choose a human-owned `kind`" and named none of them, so the
  agent chose the plainest-sounding word for "I am not sure" and silenced its own escalation.
- **AND THE LABEL IS NOT A LEVER.** `decide_kind` sends ordinary worker uncertainty to the decider
  under Autopilot EVEN WHEN the worker labelled it Hard, deliberately: the label is evidence, not
  authority to interrupt a person. An agent that reads only the `risk_class` guidance concludes the
  opposite.
- **Rejected** — making `ambiguity` escalate when the worker labels it Hard, which is the obvious
  reading of the bug. That is the auto-flow the tier exists to provide, and the neighbouring decision
  records it as deliberate. The fix belongs in what the worker is told, not in the routing.
- **Consequence** — the skill now carries a fact that the dashboard and the policy already agreed on
  and that no shipped text stated. The test fails if a kind is added to either group in `policy.rs`
  without the skill naming it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

