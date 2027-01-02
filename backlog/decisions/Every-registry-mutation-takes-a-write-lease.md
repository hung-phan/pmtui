---
id: decision-146
title: Every registry mutation takes a write lease
date: '2027-01-02T10:56:41Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — all mutation goes through `Registry::update` (`src/registry.rs:303`), which
  holds the `lease::registry_write_lock_path` lease (`src/lease.rs:159`), keyed by the registry
  path alone. `load(path)?` runs before the closure and before `save`.
- **Evidence** — `write_json_atomic` stops a torn file but not a lost update: load-mutate-save
  means the second writer silently discards the first's row. Already reachable between the
  dashboard and the spawn broker, and routine once a CLI mutates a watched registry. Measured
  with 12 concurrent writers each adding its own row: WITHOUT the lease 10 of 12 survived (two
  updates silently lost); with it, all 12. A budget of 100 × 20 ms was needed
  because non-blocking flock with a fixed delay is unfair (~1 waiter per round) and 12 writers
  blew a 200 ms budget.
- **Rejected** — keying on `(registry, socket)`: the FILE is what is protected. Collapsing the
  two lock failures into timeout-then-proceed: a contended lock (`Ok(None)`) must refuse,
  while an unlockable path (`Err`, e.g. a read-only mount) proceeds unlocked, because a
  dashboard that cannot pause a session is worse than an unlocked write.
- **Consequence** — a corrupt registry can never be overwritten with an empty one, and an
  action can fail for contention. Do not add a mutation path that bypasses `update`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

