---
id: decision-176
title: 2026-12-18 — a finished job is called finished, not paused
date: '2027-01-02T10:57:16Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — a disabled job row (finished, kept because its worktree is dirty or it failed)
  reads `finished` in its list row and preview head, and its Board card reads `FINISHED`. It stays
  in the Board's PAUSED column, as a staged spawn does. Answers the Limit of "a finished job row
  offers no resume", earlier.
- **Why** — the same lie in three more places: `paused` tells a human to resume, and resume refuses
  a job. A disabled job is one that failed, needs a human, or was done or cancelled with
  uncommitted work (`disable_row`).
- **`p` refuses a job, local as far** — the review found a local `p` on a RUNNING job still killed
  it and disabled the row, which then read "finished" for a job that was interrupted. The far
  host's `session --pause` already refused a job and the `p` chip was already hidden, so the local
  key now refuses too; `d` is how a job is cancelled. Each site already special-cases `spawn_staged` the same way, so this is one more arm per
  site rather than a new posture on the wire. The glyph stays the paused one.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

