---
id: decision-140
title: The lock liveness probe is read-only
date: '2027-01-02T10:56:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — `src/lease.rs:222` probes a lock without creating the lock file, and reports
  "unknown" on error.
- **Evidence** — several pmtui tests use the file's existence as proof that `ensure_daemon`
  ran, so creating it breaks them.
- **Rejected** — treating `Err` as "held". flock has no peek, so a free lock is briefly held by
  the probe itself; pmd's startup retries cover that window.
- **Consequence** — keep the hold minimal and never let the probe create state.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

