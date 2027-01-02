---
id: decision-124
title: A confirmed-dead pane escalates a Capability stop
date: '2027-01-02T10:56:16Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `src/job_engine/drive.rs:912` probes for a dead pane and escalates rather than
  typing into a corpse.
- **Evidence** — a dead pane misclassifies BOTH ways: `remain-on-exit` leaves a bare `❯` (reads
  Idle, nudged forever), and an empty capture falls to Busy (a misleading "wedged" Stuck 30 min
  later).
- **Rejected** — kill-and-relaunch: `has-session` is TRUE for a corpse, so it cannot be the
  test. `pane_dead` defaults to not-dead and an error reads the same, so it never escalates on
  a guess.
- **Consequence** — the escalation is the only exit; a human acts on it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

