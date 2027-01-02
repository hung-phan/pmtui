---
id: decision-104
title: A listing is identified by both its keys, not by deserializing (2026-12-05)
date: '2027-01-02T10:55:53Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `remote::fleet::parse_document`'s `Listing` requires BOTH `registry` and
  `sessions`. Neither carries `serde(default)`. `message --list --json` always prints both
  (`render_list_json`), and its failure document prints neither.
- **Evidence** — with either defaulted, ANY json object deserialized as
  `Listing { registry: None, sessions: [] }`, so the poll took the `Ok` arm and CLEARED that host's
  rows — the exact outcome the module exists to prevent ("an unreachable host KEEPS its last
  rows"). Measured in CI: a stub `ssh` that answered every invocation with a `pmtui session`
  result document had the poll thread wipe a seeded snapshot, failing three dashboard tests that
  pass locally because the race goes the other way. A host answering `--list` with a failure
  document, a usage document, or an ssh banner that happens to be json would have done the same in
  production.
- **Rejected** — identifying the listing by its exit code: a zero exit with junk is already
  handled separately (`"unreadable listing"`), and ssh's exit code is the remote command's, which
  an old pmtui sets to 2 for a usage error it still prints json for. Also rejected: fixing only
  the test's stub — the stub found a production defect, so the stub now answers both forms and the
  parser is strict.
- **Consequence** — `parse_document` returns `Some` only for a real listing, so a host that
  answers anything else is an ERROR with its rows intact. `src/remote/tests/fleet.rs`'s
  `junk_is_not_an_empty_fleet` now holds five non-listings, including the two documents this
  product itself prints.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

