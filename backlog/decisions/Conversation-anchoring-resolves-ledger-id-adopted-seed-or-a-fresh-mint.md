---
id: decision-44
title: Conversation anchoring resolves ledger id, adopted seed, or a fresh mint
date: '2027-01-02T10:54:49Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `src/job_engine/session.rs:202`, with a one-shot resume-then-create fallback
  for a dead seed.
- **Evidence** — this is reached ONLY when the tmux session is not alive, which is what makes
  "cid present AND `resume_unconfirmed`" prove the prior resume died.
- **Rejected** — a repeatable create.
- **Consequence** — clear the flag after that one create, or a live conversation gets
  re-created.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

