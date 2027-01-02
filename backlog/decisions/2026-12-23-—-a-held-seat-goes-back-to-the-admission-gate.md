---
id: decision-244
title: 2026-12-23 — a held seat goes back to the admission gate
date: '2027-01-02T10:58:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A job held on an unreadable receipt kept its queue slot for ever, and `live_child_budget` subtracts
`self.spawn.jobs.len()`. So `MAX_LIVE_CHILDREN` (16) held jobs stopped spawning for EVERY project on
the host, permanently, with no deadline and nothing in `step_spawns` to drop the seat. Reachable
without malice by downgrading pmtui with jobs in flight.

**Chosen.** Past `HELD_SEAT_GRACE_MS` (60s) the held job's phase becomes `Done`, so the existing
`retain` drops it from the IN-MEMORY queue, and it re-enters through `discover_spawn_requests` —
which weighs it against `MAX_LIVE_CHILDREN` like any other request. One `note_once` line says so.

**This is NOT the forbidden fix, and the distinction is the whole point.** The row forbids EXCLUDING a
held job from the budget, correctly: an excluded job stays queued, so when its hold ends it advances
and launches with nothing left to check, breaching the ceiling by N. A DROPPED job has to be admitted
again. `a_released_seat_is_re_admitted_under_the_ceiling_not_around_it` pins exactly that — the freed
seat admits the request that was waiting, and the released one then waits for a slot.

**A SHORT hold still keeps its seat.** 60s is far above a frame (the sibling test drives 150ms frames)
and far below "for ever", so the pre-launch reservation argument the row makes is preserved and
`a_receipt_that_becomes_unreadable_between_two_frames_stops_the_launch` passes unchanged.

**The row's blocking claim was WRONG.** It said releasing the seat means deciding what a held job IS:
"not live, not finished, not re-queueable". The third is false, and it is what kept the row open. A
queue entry is MEMORY; the durable state is the row and the receipt. The broker already resumes a
request it does not hold in memory — that is the documented crash/restart path (`precheck` →
`recover_row`) — and the harvest iterates the REGISTRY rather than `spawn.jobs`, already holding on
the same unreadable receipt and keeping everything. So dropping one job is a restart of that one job,
which is why this is a 37-line change rather than a design project.

**The reporting half closes with it.** The row proposed "a second counter in `step_spawns`, racing
discovery for the one status line there is". Past the grace the case converges on the DISCOVERY hold,
which already has a count and a status line. No second counter.

**Known cost.** 60s is a judgement with no measurement behind it: too short and a transient hold loses
its exact-phase resume and re-runs `precheck` for that one job (harmless); too long and the host stays
stuck for that minute. And a released job whose request FILE was deleted by hand while its receipt is
unreadable is re-adopted only at the next dashboard start — today it sits in the queue doing nothing
instead, so that is not a regression.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

