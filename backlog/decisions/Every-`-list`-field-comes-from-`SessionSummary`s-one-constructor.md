---
id: decision-117
title: Every `--list` field comes from `SessionSummary`'s one constructor
date: '2027-01-02T10:56:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — `SessionSummary::of` (`src/view/summary.rs:102`) is the single projection of a
  session for every surface outside the dashboard's frame. Add a field there, never to the CLI.
- **Evidence** — `--list` used to be seven hand-written fields, so an agent could address a peer
  but not tell a working one from a blocked one, and a coordinator cannot coordinate on an
  address book. The surface had already drifted: it printed `display_name` RAW while the
  dashboard passed the same field through `normalize_display_name` — one field, two answers.
- **Rejected** — promoting `reachable` into the state. A line answers two questions kept apart:
  the state says what the peer is doing, the tags say whether its pane can take a message, and a
  reachable peer can still be mid-turn. Also rejected: serializing `ProjectView`
  (`src/view/mod.rs`) — it is the TUI's working set, with `step_id`, `turn_trace`, the
  parked-advice queue and handles to detached work.
- **Consequence** — `working` is a TRI-STATE read from the engine hook's turn-end signal FILE,
  so a one-shot read gets the authoritative answer; `null` means NOT KNOWN and an agent is told
  never to read it as idle. Pane confirmation is reported separately as `working_confirmed`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

