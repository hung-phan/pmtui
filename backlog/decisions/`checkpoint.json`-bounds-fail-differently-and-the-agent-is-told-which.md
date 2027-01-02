---
id: decision-37
title: '`checkpoint.json` bounds fail differently, and the agent is told which'
date: '2027-01-02T10:54:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Worker launch and the codex identity" group in `docs/decisions.md`.

- **Decision** — over the whole-file limit the reload is refused. A single over-long list keeps
  its oldest entries and names what went under `dropped`. An over-long ACTIVITY list is refused
  outright.
- **Evidence** — refusing the whole file cost a session its entire continuity for ONE item past
  a list cap, while refusing files of 2 KB against a 64 KiB budget.
- **Rejected** — dropping an activity silently: each activity is a handle to detached work, so
  dropping one orphans a process.
- **Consequence** — the stated caps and the enforced constants are held together by a test.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

