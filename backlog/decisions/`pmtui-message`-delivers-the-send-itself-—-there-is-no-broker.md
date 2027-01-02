---
id: decision-118
title: '`pmtui message` delivers the send itself — there is no broker'
date: '2027-01-02T10:56:09Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — the command delivers through the same `send_decision` gate and the same
  `input.lock` as the dashboard's `s` (`src/bin/pmtui/message_cli.rs`), with no dashboard
  running.
- **Evidence** — spawn needs the dashboard because only the dashboard may turn a request into a
  registry row. A message writes no ledger, no `answers.json` and no row, so there is nothing
  for a broker to own.
- **Rejected** — a mailbox, polling, or a blocking wait. A reply is just a send back; two
  agents waiting on each other's turn is a deadlock nothing would clear.
- **Consequence** — `--list` exits 0 whenever the registry could be read, and both forms print
  their JSON document on a nonzero exit too: `spawn --status --json` and `message --list --json`
  once exited 1 with a bare stderr line, so an agent that asked for JSON parsed an empty string
  and learned nothing. The hop bound is six sends per `HOP_WINDOW_S = 600`
  (`src/message.rs:22-24`), enforced in the SENDER's own state and never carried in the
  envelope — a hop count an agent has to echo is reset by an agent that omits it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

