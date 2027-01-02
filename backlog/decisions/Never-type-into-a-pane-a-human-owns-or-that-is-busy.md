---
id: decision-401
title: Never type into a pane a human owns or that is busy
date: '2027-01-02T12:03:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Typing into an occupied pane merges the nudge with a human's draft, and a marker that never heals blocks the poll forever.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A nudge is sent only when cadence is due, no chat lock is held, no client is attached and the agent is idle, and a deferral consumes no state. The chat marker carries a pid and is released automatically once that pid is dead or the marker is stale.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

