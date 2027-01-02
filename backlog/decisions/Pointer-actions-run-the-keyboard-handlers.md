---
id: decision-408
title: Pointer actions run the keyboard handlers
date: '2027-01-02T12:03:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A separate pointer path skips a gate the keyboard path enforces and lets a click do what a key cannot.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Every mouse target is rebuilt from the frame that was drawn and calls the same typed key action as its keyboard binding. No pointer path reimplements a confirmation, a disabled-action check, Autopilot ownership or input locking.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

