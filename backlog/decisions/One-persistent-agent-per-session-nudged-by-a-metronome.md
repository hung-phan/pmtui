---
id: decision-46
title: One persistent agent per session, nudged by a metronome
date: '2027-01-02T10:54:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `src/job_engine/`: the agent is born once and nudged via `send_keys`; it is
  never respawned per wake. Two decoupled clocks: the 500 ms liveness sweep and the ledger
  cadence.
- **Evidence** — the engine is split one file per concern for this reason.
- **Rejected** — a machine `Done`. Done is human-only (`docs/SPEC.md` §7 "Who Decides, and
  Safety").
- **Consequence** — no machine declares a project done.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

