---
id: decision-45
title: A report written before an answer was delivered is deferred
date: '2027-01-02T10:54:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `src/job_engine/marker.rs:620`: if the newest of `{answered, nudged}` is an
  answer, an answer is owed and undelivered, so the report is uninformed and is deferred.
- **Evidence** — only a NUDGE tells the agent anything, so a report written before that nudge
  cannot know about the answer.
- **Rejected** — testing `pending_context` alone (a decider auto-approval is legitimately new),
  and matching on question text — the agent rewords a re-raised decision. Also rejected:
  dropping the report. `Ok(None)` defers it, and the nudge delivers it.
- **Consequence** — deferred, never dropped.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

