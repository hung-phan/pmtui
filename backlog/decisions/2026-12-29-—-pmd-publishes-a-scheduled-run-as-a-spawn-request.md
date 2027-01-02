---
id: decision-268
title: 2026-12-29 — pmd publishes a scheduled run as a spawn request
date: '2027-01-02T10:59:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** When a session's daily schedule is due, pmd stamps `schedule_fired_day` through its
one ledger writer and then publishes one spawn request into that session's own `spawn-requests/`.
pmd does not claim or launch it. The request id is a hash of (session id, local day index), shaped
as a v4 UUID. The evaluation runs in `JobScheduler::tick` before the run-state router, so a parked
or not-yet-due row keeps its appointment.

**Why.** The spawn request is already the way a session asks for a child, with a claim, a receipt
and a replay guard. Stamping first means a crash loses one firing; stamping after could publish on
every 500 ms sweep. A run found more than an hour late is recorded and not sent.

**Rejected.** A nudge into the parent: it consumes `pending_context`, `open_stops` and the report
debt watermarks, and re-parks the row. Bumping `control.json`'s wake generation: it re-creates
regression I1. A random request id: two publishers of one day could make two children.

**Consequence.** A Standard row has no clock, because pmd does not tick it. A request waits until a
dashboard or a headless broker claims it. The SPEC no longer forbids the supervisor every read of
a spawn file, because `publish_request` reads an existing request of the same id.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

