---
id: decision-365
title: A signal shortens a wait; it never makes a row due
date: '2027-01-02T12:02:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A nudge that makes a row due re-creates the cadence regression, and a human-turn byte read as a worker wake clears report debt before the report arrives.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Event signals and bells may only shorten the wait before the existing periodic checks run, and the periodic poll is never removed. No signal makes a row due on its own.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

