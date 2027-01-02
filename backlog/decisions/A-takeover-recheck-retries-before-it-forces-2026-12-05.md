---
id: decision-94
title: A takeover recheck retries before it forces (2026-12-05)
date: '2027-01-02T10:55:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `confirmed_dashboard_takeover`'s post-prompt recheck uses
  `wait_for_lock(.., FORCE_TRIES)` rather than a single `claim`.
- **Evidence** — the old pmtui can exit cleanly between the clean-handoff wait timing out and the
  force prompt being answered, and a single non-blocking attempt landing in that window reports a
  free lock as held — then SIGTERMs a process that is already gone. Reproduced as a flake in this
  file's own `startup_handoff_rechecks_a_naturally_released_lock_before_force`: three failures in
  about six full-suite runs, each one reaching the `unreachable!` force callback. Ten consecutive
  green runs after the change.
- **Rejected** — making the test tolerant: it was reporting a real single-shot race, the same one
  `lease::acquire_with_retry` documents ("a contended attempt is not proof of a live owner").
- **Consequence** — the recheck's error context names the wait, not the claim, and a test asserts
  on that wording.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

