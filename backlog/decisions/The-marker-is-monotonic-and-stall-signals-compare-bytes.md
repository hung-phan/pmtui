---
id: decision-398
title: The marker is monotonic and stall signals compare bytes
date: '2027-01-02T12:03:25Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A replayed marker re-triggers a stale block, while prose reading or an unbounded wait either stops a healthy agent or never escalates a dead one.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
The agent overwrites one stable marker with a seq strictly greater than before; the harness only stats and reads it and ignores any seq not greater than the last disposed. A stall counts only on byte-identical status and next_step, or on a marker still unparseable after a recheck, and every stall path keeps a bounded escalation rather than waiting on max_wakes.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

