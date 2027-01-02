---
id: decision-409
title: A view projects runtime truth and never acts on it
date: '2027-01-02T12:03:36Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A surface that can both record and act cannot be trusted as a record, and a cached or hand-set status makes the board lie about what the fleet is doing.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Lanes, gates and listings are projections of live session and Autopilot state computed at render time: no manually assigned status, no machine-owned Done column, no drag between observational states, no cached totals, no durable decision archive, and no work object above a session. A read surface — the quick switcher, the oversight gate, pmd doctor — never creates, denies, rewrites, delays, approves, retires or repairs anything, and takes no lock.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

