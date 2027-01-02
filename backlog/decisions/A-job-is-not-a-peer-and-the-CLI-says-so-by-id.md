---
id: decision-116
title: A job is not a peer, and the CLI says so by id
date: '2027-01-02T10:56:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — `--list` omits job rows and `--to <job-id>` answers 1, never 3. The guard runs
  BEFORE the hop ledger.
- **Evidence** — the composer probe (`is_bare_prompt || is_codex_composer || claude_box`) was
  asked engine-blind, and measured on a real pane a well-behaved `claude -p` leaves only its
  result — but a running job that echoes a bare `>`/`❯`, or prints any `›`-led line that is not
  a numbered option, read as sendable. `› Ready` is this repo's own stub fixture.
- **Rejected** — letting the pane decide, and classifying the refusal as retryable: an agent
  polling a job spent its whole hop budget learning nothing. Also rejected: marking a job in the
  list the way `self` is marked — you need to know which row is you, whereas a job has no use in
  a list of who you can talk to.
- **Consequence** — a refused job send costs no hop budget. Ask about a job with
  `spawn --status`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

