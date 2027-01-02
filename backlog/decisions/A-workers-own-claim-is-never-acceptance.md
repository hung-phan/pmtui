---
id: decision-396
title: A worker's own claim is never acceptance
date: '2027-01-02T12:03:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Trusting a self-report advances unverified code and records a false outcome.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Completion is proven from outside the worker: repository evidence (a real commit, tests added and passing, diff scope) for a phase, and a harness-written result payload for a one-shot child, with malformed payloads rejected rather than guessed at. An exit code or an agent's own done line is not acceptance.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

