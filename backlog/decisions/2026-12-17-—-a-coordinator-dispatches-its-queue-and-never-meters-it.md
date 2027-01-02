---
id: decision-164
title: 2026-12-17 — a coordinator dispatches its queue and never meters it
date: '2027-01-02T10:57:02Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the coordinator skill's step 4 says "Dispatch everything in `next`", and a request
  the product cannot start yet "stays where it is. It reports `queued`. Ask again under the same
  request id." The CLI's `queued` detail now names BOTH causes: no dashboard has claimed it yet, OR
  it is waiting for a free child seat.
- **Why** — step 4 said "Take work from `next` while slots are free" while the same skill's Do-not
  list forbids rationing, and there IS no observable slot: `MAX_LIVE_CHILDREN` and
  `MAX_UNFINISHED_PER_PARENT` are internal and never reported to an agent. The detail string said
  only "no dashboard has claimed it yet", which reads as a fault when the truth is that the request
  is durable and over the global ceiling. The one state an agent must handle correctly was
  described to it as the one state that means something is broken.
- **Evidence** — `a_coordinator_does_not_ration_its_own_fan_out`'s new assertions fail on a revert;
  the existing `!prose.contains("waits its turn")` guard still holds, because the new wording
  defers the REQUEST rather than asking the loop to wait on a cap.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

