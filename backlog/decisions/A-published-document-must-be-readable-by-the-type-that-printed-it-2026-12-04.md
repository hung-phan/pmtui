---
id: decision-145
title: A published document must be readable by the type that printed it (2026-12-04)
date: '2027-01-02T10:56:40Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Registry and leases" group in `docs/decisions.md`.

- **Decision** — every field of `SessionSummary` carrying `skip_serializing_if` also carries
  `serde(default)` (`src/view/summary.rs`). Held by two round-trip tests over the EMPTY cases,
  in `src/view/tests/summary.rs`.
- **Evidence** — `next_action` had `skip_serializing_if = "String::is_empty"` and no default, so
  `pmtui message --list --json` omitted the field for any session with no hint and then could not
  parse its own output: serde answered `missing field next_action at line 54 column 5`. One
  hintless session made the WHOLE listing unreadable, so a host contributed zero rows. Measured
  against a real 10-session fleet. Every other skipped field is an `Option`, which serde already
  treats as optional on the way in; a `String` is not, which is why this was the only one.
- **Rejected** — fixing it in the reader (a tolerant local struct). The defect is in the
  published surface: any consumer deserializing it was broken, not just this one.
- **Consequence** — adding `skip_serializing_if` to a non-`Option` field without `default` is a
  wire-breaking change. The round-trip tests assert the emptied shape, not the populated one,
  because the populated case always worked.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

