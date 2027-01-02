---
id: decision-141
title: A remote row's rows are never dropped to force a refresh (2026-12-04)
date: '2027-01-02T10:56:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — after a delegated lifecycle verb the dashboard leaves the host's snapshot alone
  and waits for the next poll (≤ `POLL_INTERVAL`).
- **Evidence** — an `invalidate()` that cleared the reading was built and reverted: on a live
  dashboard it made all ten rows from that host disappear for five seconds, and the sessions pane
  fell back to "press n to create a session".
- **Rejected** — forcing an immediate re-poll. A row that vanishes reads as a session that
  ended, which is the failure the keep-last-known rule exists to prevent; a few seconds of stale
  state is the cheaper wrong.
- **Consequence** — a delegated change appears on screen up to one poll interval late. That is
  deliberate.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

