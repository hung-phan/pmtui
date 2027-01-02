---
id: decision-100
title: The value guard tests this surface's flags, not a leading dash (2026-12-06)
date: '2027-01-02T10:55:49Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `session_cli::KNOWN_FLAGS` lists every argument the surface accepts, and a value
  is refused only when it IS one of them.
- **Evidence** — the guard existed because `--rename --json` once stored the literal name
  `"--json"`, and it tested `v.starts_with("--")`. But `--message`, `--rename` and `--answer`
  carry human prose delegated from the dashboard: typing `--force a rebuild` into the composer on
  a remote row answered `usage_error` with `--message needs the message text`, while the identical
  text on a LOCAL row was delivered. Reproduced against a scratch registry before and after.
- **Rejected** — a `--` terminator: it needs parse support on both sides and a human would still
  have to know about it. The flag list is the thing the guard was actually about.
- **Consequence** — a new argument must be added to `KNOWN_FLAGS` in the commit that parses it, or
  the guard stops protecting it. A test asserts every listed flag is still refused as a value.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

