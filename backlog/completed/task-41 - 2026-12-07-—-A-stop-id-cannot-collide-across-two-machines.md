---
id: TASK-41
title: 2026-12-07 — A stop id cannot collide across two machines
status: Done
assignee: []
created_date: '2027-01-02T11:01:39Z'
labels:
  - journal
dependencies: []
ordinal: 41000
workflow_history:
  - at: '2027-01-02T11:01:40Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `marker.rs` appends a uuid to the stop ids it mints, matching
`job_engine/stops.rs`, which always had one.

**Why** — the stop id is how an answer reaches its question, and `submit_answer` resolves the row
from the selection, which `refresh` can move while the answer field is open. Every component of
`stop-{project_id}-{i}-{report_generation}-{now}` can match across two machines: `project_id` is
the project's folder name, so a collision makes it identical by definition; `i` is 0 for a first
stop; `report_generation` starts equal; `{now}` is only seconds. Two same-named sessions blocking
in the same second minted one id, and an answer typed for either could be accepted by the other.

**I WAS WRONG THAT THIS NEEDED A MIGRATION.** I told the human the format is persisted and would
need a migration plan. It does not: a stop id is opaque everywhere — every site compares it with
`==` and nothing parses, splits or prefix-matches one — so old ids keep matching themselves. The
real risk was the opposite one, idempotency: if a report could be disposed twice, today's id would
be identical within a second and a uuid would mint two ids for one stop. `marker_already_disposed`
dedups the exact marker revision and `report_generation` increments per accepted report, so it
cannot happen. Establishing both is what turned this from a planned migration into a one-line
change.

**Evidence** — `two_same_named_sessions_blocking_in_one_second_mint_different_stop_ids` drives the
real disposer twice with the clock pinned and fails when the uuid is removed. Five tests that
asserted the exact id now pin the stable prefix, or read the minted id from the ledger and assert
everything else names that one.

**Follow-ups** — `UiMode::Answering` still carries no `(host, id)`, so the answer follows the
selection and this uuid is what makes that safe rather than a captured key.
<!-- SECTION:FINAL_SUMMARY:END -->
