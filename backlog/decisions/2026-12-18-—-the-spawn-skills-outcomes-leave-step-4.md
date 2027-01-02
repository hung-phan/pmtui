---
id: decision-187
title: 2026-12-18 — the spawn skill's outcomes leave step 4
date: '2027-01-02T10:57:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `skills/pmtui-spawn/SKILL.md` keeps its 7-step procedure short. Step 4 now reads
  `state` and points to two sections: "What each state means" (one item per state, `done` ending in
  two named checks) and "What each error code means". Step 4 and the `done` item both name those
  checks, so an agent that follows only the steps still reaches them. Step 5 polls "until `state` is
  no longer `in_progress` or `queued`". Written in ASD-STE100 strict style; lint finds nothing.
- **Why** — the human asked to update the spawn skill and comply with the ASD-STE100 skill. Old
  step 4 held every outcome and every error code as one nested list, 30 lines deep.
- **Evidence** — an independent review found the move hid the ownership check and the
  omitted-field caveat from a step-only reader, and left "final state" undefined; all fixed.
- **Rejected** — an outcome table: the `done` entry and several code rules run 2–4 sentences, too
  long for a table row in the raw markdown an agent reads.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

