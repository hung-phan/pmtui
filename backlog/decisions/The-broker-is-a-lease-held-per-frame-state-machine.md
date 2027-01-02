---
id: decision-123
title: The broker is a lease-held per-frame state machine
date: '2027-01-02T10:56:15Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Spawn, children and the broker" group in `docs/decisions.md`.

- **Decision** — `src/bin/pmtui/app/spawning.rs`: non-blocking, per-frame, and the write
  ordering is what makes a double launch impossible.
- **Evidence** — the ordering IS the invariant: a `claimed` receipt is written before any side
  effect, `launch.state = attempted` is persisted before the launch, nothing launches from
  `attempted`, and every registry write revalidates the row it changes.
- **Rejected** — sleeping or polling anywhere in this path.
- **Consequence** — exactly-once survives a crash at any point; do not reorder these writes.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

