---
id: decision-119
title: '`d` writes the cancel receipt for a session too'
date: '2027-01-02T10:56:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Spawn, children and the broker" group in `docs/decisions.md`.

- **Decision** — `write_cancel_receipt` (`src/bin/pmtui/app/spawn_harvest.rs:400`) writes the
  `cancelled` receipt for a job AND for a session.
- **Evidence** — the `is_job` guard was correct while every brokered row was a job, and became
  a defect the moment `--session` shipped: a closed session read `ready` in `spawn --status` for
  good while `message --list` correctly showed it gone. One child, two answers — the drift
  `SessionSummary` exists to prevent elsewhere.
- **Rejected** — leaving `ready` standing. It was the answer the parent already had at exit 0,
  so replacing it once the session is gone is the honest later answer to the same question.
  Also rejected: letting a session be `--cancel`led — the harvest only considers job rows, so a
  marker written for a session would be acted on by nobody and polled at 3 forever.
- **Consequence** — a job's recorded terminal outcome is still never overwritten; the
  terminal-state check owns that, not the form. Closing a session is the human's `d`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

