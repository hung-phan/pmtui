---
id: decision-42
title: pmtui acts by writing files; spawning pmd is the one exception
date: '2027-01-02T10:54:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `src/bin/pmtui/main.rs`: pmtui acts by writing `.project-state/` files, one
  module per concern, and only Autopilot may spawn a detached pmd.
- **Evidence** — `state.json` is pmd's ledger, and pmd is its sole writer.
- **Rejected** — pmtui writing a ledger anywhere.
- **Consequence** — `m` parks the driving and keeps the conversation; `p` puts the whole session
  down.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

