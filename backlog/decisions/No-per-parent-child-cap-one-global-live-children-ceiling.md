---
id: decision-122
title: No per-parent child cap; one global live-children ceiling
date: '2027-01-02T10:56:14Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Spawn, children and the broker" group in `docs/decisions.md`.

- **Decision** — `spawn::MAX_LIVE_CHILDREN = 16` (`src/spawn/mod.rs:54`) is the only ceiling.
  It counts live children plus the queued ones, globally, read from the previous frame's views.
  Over it a request is left UNCLAIMED rather than refused: it stays durable, the caller reads
  `queued` (exit 3), and it is claimed when a child exits.
- **Evidence** — `MAX_CHILDREN_PER_PARENT = 5` counted ROWS, not running children: `children_of`
  counted every row with that `spawned_by`, and `finish_job_row` keeps the row for a job that
  failed, was cancelled, ended without a result, or finished with uncommitted work. Five such
  corpses and the parent could never dispatch again, answered with `PlanRefusal::NotYet` — not
  an error — so the agent waited for a slot that would never free, while the one code that
  would have reached a human (`ErrorCode::ChildLimitReached`) had no constructor anywhere in
  the tree. Separately measured: `MAX_UNFINISHED_PER_PARENT = 16` (`src/spawn/mod.rs:57`) is
  not a ceiling — a job leaves `spawn.jobs` the moment it has LAUNCHED, so seventeen requests
  produced seventeen running children in a single pass with an empty queue.
- **Rejected** — the per-parent cap, `children_of`, `ErrorCode::ChildLimitReached` and
  `nested_spawn_refused`, all deleted. A row-count cap cannot be made correct, because a corpse
  holds a place. `nested_spawn_refused` let a coordinator delegate work but never delegate
  COORDINATION, and it aimed at a child that cannot reach the command anyway: a JOB is given no
  `ManagedEnv`, so it cannot name itself — a refusal by construction. Also rejected: a fresh
  liveness probe per frame, which would double the tmux calls per refresh to sharpen a number
  that only has to be approximately right.
- **Consequence** — nothing bounds how deep children go; the remaining guards are the engine's
  own rate limits and a human watching rows, so the dashboard says on screen that requests are
  waiting. `MAX_UNFINISHED_PER_PARENT` paces concurrent LAUNCHES and caps nothing. Any future
  ceiling must count LIVE children, never rows. Deferring is honest here only because a slot
  genuinely frees.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

