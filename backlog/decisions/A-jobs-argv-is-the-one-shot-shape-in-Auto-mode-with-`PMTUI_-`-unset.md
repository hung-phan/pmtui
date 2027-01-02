---
id: decision-41
title: A job's argv is the one-shot shape, in Auto mode, with `PMTUI_*` unset
date: '2027-01-02T10:54:46Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Worker launch and the codex identity" group in `docs/decisions.md`.

- **Decision** — `src/worker/launch.rs:166`.
- **Evidence** — `PermissionMode::Auto` is the only posture that works unattended: under
  `acceptEdits` every Bash call is DENIED, so a job asked to build reports failure having run
  nothing. A job's pane inherits the tmux server's env, which inherited the dashboard's, so
  without the unset a job publishes spawn requests as the dashboard's session.
- **Rejected** — reusing the managed-session environment.
- **Consequence** — the argv must keep unsetting the managed-session variables.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

