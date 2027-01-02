---
id: decision-190
title: 2026-12-18 — `pmtui --version` exists, for a person
date: '2027-01-02T10:57:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `pmtui --version` (and `-V`) prints `pmtui <crate version>` and exits 0, as
  `pmd --version` already did. `pmtui --help` now lists it, lists the `session` verb, and says a
  spawn asks for a child job (or a session with `--session`) rather than "a Standard child
  session".
- **Why** — found using the product: checking the installed version answered `unknown argument
  "--version"`. The 2026-12-04 entry rejected `--version` only as a VERSION-SKEW PROBE, since a host
  that predates the flag cannot answer it; that still holds, and remote callers still read
  `session`'s `command` field. A person asking "which pmtui is this" is a different need.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

