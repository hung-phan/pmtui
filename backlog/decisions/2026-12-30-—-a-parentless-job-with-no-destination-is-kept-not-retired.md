---
id: decision-283
title: 2026-12-30 — a parentless job with no destination is kept, not retired
date: '2027-01-02T10:59:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** in `finish_job_row`, a launch with no `spawned_by` whose destination directory yields
neither its receipt nor its request keeps its row, its log and its checkout, and says so. A row
whose NAMED parent genuinely left the session list still retires, which is unchanged.

**Why.** `find_requests_dir` names the scheduler's directory only on positive evidence, and the
harvest read that absence as "nobody is waiting". For a parent session that left, that is true. For
a scheduled task it is false: its human is waiting, and retiring deletes the only copies of what the
job did. The absence is never normal either — `SpawnBroker::retire` removes only the expired
REQUEST and keeps the receipt for good as its tombstone, so a missing receipt means the store
moved, was recreated, or is an empty mount.

**Evidence, and the two readings it took.** `pmtui-codex` reported the loss and I could not
reproduce it: four instrumented runs showed the replacement holding the receipt and nothing lost. It
then reproduced BOTH outcomes, twice each, and named the discriminator — `launch.outcome`.

- **`None`, before readiness finishes:** `SpawnJob.dir` is still live, so `record_outcome` rewrites
  the receipt at that pathname and a replaced store RECEIVES the answer. Nothing is lost. This is
  what I measured, correctly, about the wrong state.
- **`Ready`, after the Done phase leaves `spawn.jobs`:** the destination is re-derived from the row
  and the files alone, neither exists, and the attested clean row retires. The replacement holds
  nothing, the moved-aside receipt still reads `ready`, and the state directory and checkout are
  gone.

My own first test waited for the CHECKOUT, which arrives long before readiness finishes, so it
pinned the safe timing and reported the defect absent. Both timings are now tests, because a guard
with only the failing case recorded invites the next reader to widen it over the case that was
already safe.

**Alternative rejected:** a provenance field on the row, which the backlog proposed. It would have
meant a registry migration to distinguish "the store moved" from "the answer aged out" — a
distinction that does not exist, because the receipt is never removed. Also rejected: returning the
directory whenever it is readable, so the answer is always written. The same lookup is orphan
recovery's permission to adopt a parentless staged row, and an adopted `Pending` row goes through
`discard_unstarted`; `tests/spawn_broker.rs` protects that case expressly.

**Consequence:** a scheduled job whose store is missing waits instead of disappearing, and
restoring the store answers it and retires it normally. A stale `ready` in a store nobody restores
is the remaining cost, and it is a tombstone rather than a loss.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

