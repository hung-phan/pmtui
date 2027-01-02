---
id: decision-120
title: '`answered` takes the launch kind, because `ready` means opposite things'
date: '2027-01-02T10:56:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Spawn, children and the broker" group in `docs/decisions.md`.

- **Decision** — `answered(state, kind)` (`src/bin/pmtui/spawn_cli.rs:636`): `ready` is exit 0
  for a session and the 3 family for a job.
- **Evidence** — for a job `ready` means "the run started", and treating a launch as an answer
  is the single mistake the whole exit-code surface is shaped to prevent; the table used to
  promise `ready` at 0 under the heading "the thing you asked for happened". For a session no
  result is coming, so a 3 there would never end.
- **Rejected** — one vocabulary for both forms. Also: `outcome_unknown` answers neither form
  and stays out of the published tables, while keeping its `exit_code` arm because the match is
  exhaustive over the enum.
- **Consequence** — one test pins the predicate and the help text together; they are the pair
  that drifted. The tables themselves live in `AGENTS.md`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

