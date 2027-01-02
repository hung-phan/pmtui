---
id: decision-103
title: A remote send is gated by the far host, never by the local pane (2026-12-05)
date: '2027-01-02T10:55:52Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `App::plan_send` returns `SendPlan::Send` immediately for a target whose row
  carries a `host`, skipping the local probe and the chat-lock check. `App::deliver` returns
  `Result<Option<String>>` so the HOST'S words become the status line; `receipt` is the local
  gate's wording and a remote send never passed through it.
- **Evidence** — `send::probe` asks THIS machine's driver, which reports a pane on another machine
  dead, so every remote submit answered "no agent running — press Enter to open one" and the
  `deliver_remote` branch below was unreachable. The chat lock is worse than useless there: it
  reads `ProjectPaths::for_session(&t.root, &t.id)` under a root that is not this machine's.
- **Rejected** — probing the far pane from here: that is ssh on a keypress path, and the far
  `pmtui session --message` already runs the SAME `send_decision` under the far `input.lock`, so a
  local probe could only disagree with the authority. Nothing is weakened: an attached human or a
  pmd nudge over there still refuses, with exit 3 carried back.
- **Consequence** — a refused remote send surfaces as an error, never as a success. A new local
  gate added to `plan_send` must sit BELOW the remote arm or it will refuse every remote send.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

