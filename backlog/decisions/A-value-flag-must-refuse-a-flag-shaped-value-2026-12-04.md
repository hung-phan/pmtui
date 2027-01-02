---
id: decision-143
title: A value flag must refuse a flag-shaped value (2026-12-04)
date: '2027-01-02T10:56:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — in `pmtui session`, a value that begins `--` is a MISSING value, not a value
  (`src/bin/pmtui/session_cli.rs`).
- **Evidence** — measured on a live registry: `--rename` followed by `--json` stored the literal
  display name `"--json"` on the real dev-dsk, because the next token was taken on sight. An
  empty name is still expressible (`--rename ''` is an empty string, not a `--` prefix), so
  nothing legitimate is lost.
- **Rejected** — accepting any next token, which is what the other surfaces' `VALUE_FLAGS` loops
  do. They have the same latent hazard; this is the one that was observed causing a bad write.
- **Consequence** — a caller cannot pass a value that begins with `--`. No current verb needs one.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

