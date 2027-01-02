---
id: decision-134
title: '`display-message` takes the pane form (2026-12-09)'
date: '2027-01-02T10:56:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — `exact_pane`'s table lists `display-message` under the PANE form (`=<name>:`),
  not the session form.
- **Evidence** — all six call sites pass `exact_pane`, and with the bare session anchor tmux exits
  0 printing NOTHING. `session_created`'s own note records what that silence disabled: the
  marker-independent orphan reap, quietly. The table had said the opposite, so following it on a
  new probe reproduced exactly that silent failure.
- **Consequence** — a doc table a reader trusts is as load-bearing as the code. This one was wrong
  for a subcommand whose failure mode is a zero exit and no output, which no caller notices.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

