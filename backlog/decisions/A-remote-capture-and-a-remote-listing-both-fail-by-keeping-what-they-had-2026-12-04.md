---
id: decision-144
title: >-
  A remote capture and a remote listing both fail by keeping what they had
  (2026-12-04)
date: '2027-01-02T10:56:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — `RemoteFleet::preview` caches a `capture-pane` per remote pane on a background
  thread with an in-flight guard, and a FAILED capture keeps the previous text rather than
  blanking the pane (`src/remote/fleet.rs`). The same rule the session listing already follows.
- **Evidence** — ssh is 200–500ms and `refresh` runs several times a second, so a synchronous
  capture would freeze the frame for longer than the frame lasts. Without the in-flight guard a
  cache miss spawns a thread on every frame and the connections pile up faster than they finish.
  Verified against a real host: devbox's live claude transcript renders in the Mac's preview pane.
- **Rejected** — blanking a pane that could not be read. A pane that failed one capture has not
  gone blank, and showing it empty reads as an agent that stopped printing.
- **Consequence** — the first look at a remote row says "loading from the host…" and the
  transcript appears a moment later. That is the same bargain the session poll makes.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

