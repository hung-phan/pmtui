---
id: decision-60
title: The preview mirrors the agent's own ANSI from a delta stream
date: '2027-01-02T10:55:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `src/ansi/mod.rs` parses only SGR and OSC-8 out of `capture-pane -e`, purely,
  with the style accumulator shared across rows.
- **Evidence** — `-e` is a DELTA stream: style carries across line boundaries, so a per-line
  reset renders wrapped lines white.
- **Rejected** — colour-depth probing: tests would then differ per host.
- **Consequence** — stay pure and never panic on a malformed escape.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

