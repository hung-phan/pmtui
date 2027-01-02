---
id: decision-138
title: '`p` writes both switches'
date: '2027-01-02T10:56:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Session state lifecycle" group in `docs/decisions.md`.

- **Decision** — pause sets `enabled = false` AND `autonomy = Standard`
  (`src/bin/pmtui/app/lifecycle.rs:9`), so it stops the driving and ends the agent, and nothing
  restarts itself.
- **Evidence** — clearing `enabled` alone leaves the process idling; killing the pane alone has
  pmd relaunch it on the next sweep.
- **Rejected** — preserving the tier across a pause. `Enter` brings the session back for the
  HUMAN to drive; `m` is the only key that restarts the driving.
- **Consequence** — a resumed session is Standard until a human says otherwise.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

