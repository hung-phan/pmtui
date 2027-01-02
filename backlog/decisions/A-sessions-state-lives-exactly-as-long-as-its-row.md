---
id: decision-139
title: A session's state lives exactly as long as its row
date: '2027-01-02T10:56:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Session state lifecycle" group in `docs/decisions.md`.

- **Decision** — removing a row purges only that session's `.project-state/sessions/<seg>/`.
  The guard is in `purge_session_state` (`src/state/purge.rs:21`), not at the call site.
- **Evidence** — measured on a real machine: a session removed with `d` left
  `sessions/<seg>/` holding one `driver.json` with `exit_reason: failed`, because pmd's
  reconcile aborts the pruned runner and `write_driver_end` (`src/job_engine/mod.rs:856`)
  recreated the folder — `write_atomic` does `create_dir_all`. Nobody can ever read that fate:
  the dashboard lists registry rows, so once the row is gone the subtree is unreachable.
- **Rejected** — fixing it at the caller. That was done once, for job rows only, by skipping
  them in `Daemon::reconcile`, which left every other removal path hitting it. The guard moved
  onto the WRITE: `write_driver_end` returns when the state dir is absent. The `Running` handle
  may still create it, because a relaunch writes the handle before the ledger and a crash
  between the two must stay recoverable. Also rejected: `remove_dir_all` on the parents — a
  non-empty directory REFUSING is what keeps a sibling session's state and the project ledger
  alive without `tidy_empty_state_dirs` (`src/bin/pmtui/app/lifecycle.rs:595`) knowing what
  any of it is.
- **Consequence** — `d` confirms first and the confirmation NAMES what it deletes, because it
  is the only warning. A failed purge never blocks the removal; a dirty worktree cancels it.
  See `docs/SPEC.md` §9 "Lifecycle, Saved State and Failures".
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

