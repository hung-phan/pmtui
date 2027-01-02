---
id: decision-91
title: >-
  A stop id carries a uuid, because every other component can match across
  machines
date: '2027-01-02T10:55:39Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `marker.rs` mints `stop-{project_id}-{i}-{report_generation}-{now}-{uuid}`.
  `job_engine/stops.rs` already minted with one; this was the path that did not.
- **Why** — a stop id is how an answer reaches the question it answers, and `submit_answer`
  resolves the row from the SELECTION, which `refresh` can move while the answer field is open.
  An equal id is then the one thing that would let the wrong session accept the answer. Every
  component could match across two machines: `project_id` is the project's folder name, so the
  collision case — one project on a laptop and a devbox — makes it identical BY DEFINITION; `i` is
  0 for a first stop; `report_generation` is a per-session count that starts equal; and `{now}` is
  only seconds. Two namesakes blocking in the same second minted the same id.
- **THE MIGRATION WORRY WAS WRONG, and checking it is what made this a small change.** I reported
  that the format is persisted and would need a migration. It does not: a stop id is an OPAQUE
  STRING everywhere — `keys.rs`, `session_ops.rs`, `app/prompts.rs`, `job_engine/stops.rs` and
  `marker.rs` all compare it with `==`, and nothing in production splits, strips, parses or
  prefix-matches one. So old persisted ids keep matching themselves and new ones simply carry a
  longer tail. Had any reader derived meaning from the shape, this would have been a different
  change; that was worth establishing rather than assuming either way.
- **AND IT CANNOT BREAK IDEMPOTENCY**, which was the sharper risk: if the same report were
  disposed twice, today's id would be IDENTICAL within one second, and a uuid would mint a second
  id for one stop. It cannot be — `marker_already_disposed` dedups the exact atomic marker
  revision, and `report_generation` increments on every accepted report, so an id is minted once
  per (report, stop index).
- **Consequence** — five tests asserted the exact id. They now pin the stable PREFIX, or take the
  minted id from the ledger and assert everything else names THAT one, which is the stronger
  claim. `scenarios.rs` strips a trailing `-<uuid>` (shape-checked, 8-4-4-4-12 hex) from a
  recording so a scenario can still state its expectation exactly.
  `two_same_named_sessions_blocking_in_one_second_mint_different_stop_ids` drives the real
  disposer twice with the clock PINNED, so it fails when the uuid is removed rather than asserting
  a format string.
- **STILL OPEN** — `UiMode::Answering` carries no `(host, id)`, so the answer still follows the
  selection and this uuid is what makes that safe rather than a captured key. That is the
  "a prompt is local" family; see the `(host, id)` entry above.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

