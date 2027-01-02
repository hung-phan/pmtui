---
id: decision-363
title: An occurrence is keyed by its instant, not by its day
date: '2027-01-02T12:02:49Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A day key made every occurrence in one day hash alike, so a sub-daily rule fired once a day in silence.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A task's latch records the instant of the last occurrence it spent and its id hashes that instant, the latch is stamped before the run is published, and a day counts as spent when today is at or after the stamp. Catch-up stops at the midpoint to the next occurrence, and a run more than an hour late is recorded rather than sent.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

