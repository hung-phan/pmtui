---
id: decision-174
title: 2026-12-18 — a finished job row offers no resume
date: '2027-01-02T10:57:13Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — a job row that is not enabled (finished, kept because its worktree is dirty or it
  failed) says "the job is over" in its preview head, and on a far row in its preview body; `Enter`
  on one refuses up front (`refuse_if_job`), and its `Resume` chip is hidden. `Enter` on a RUNNING
  job still attaches, so it can be watched.
- **Why** — found using the product across two machines: a far finished child read "paused · Enter
  resumes", offered `Enter Resume`, and `Enter` sent `--resume` over ssh for its host to refuse.
  The local head said the same. `docs/SPEC.md` already says resume MUST be refused on a job row.
- **Staged is not finished** — a job its broker has not launched is ALSO disabled, so the review
  found a staged far job would read "over". `SessionSummary` gains an optional `staged` (omitted when
  false; an older host omits it and reads as not staged, as before), which `remote_view` maps to
  `spawn_staged`, so the existing "being created by a spawn request" arms answer for it.
- **Limit** — the list row, the preview's status word and the Board card still read `paused`, the
  posture word; a job-specific posture is a wider change than this one.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

