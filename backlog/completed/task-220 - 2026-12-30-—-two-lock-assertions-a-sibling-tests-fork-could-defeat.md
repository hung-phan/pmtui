---
id: TASK-220
title: 2026-12-30 — two lock assertions a sibling test's fork could defeat
status: Done
assignee: []
created_date: '2027-01-02T11:04:39Z'
labels:
  - journal
dependencies: []
ordinal: 220000
workflow_history:
  - at: '2027-01-02T11:04:40Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `scheduler::tests::fire`'s contended-sweep lease and
`schedule_cli::tests`'s held-write lease both take their lock with the RETRYING form instead of a
single-shot `try_acquire`.

**Why** — both failed intermittently with `Ok(None)` against a path inside their own tempdir, which
no other process can hold. The cause was already written down here three times (`takeover.rs` at
`claim`, `tests/mod.rs` at `acquire_free_lease`, `daemon/tests/mod.rs` at `lock_is_free`): a forked
child inherits every open descriptor until it execs, because CLOEXEC fires at exec and not at fork,
so a descriptor another thread just opened or released keeps its `flock` alive for the fork→exec
window. The lock is free and reads as held.

**Evidence** — `scheduler::…::watching_counts_the_enabled_entries_through_every_early_return`: 1
failure in 4 whole-lib runs, 0 in 10 after. `schedule_cli::…::a_held_write_lease_asks_again…`: 1 in
19 whole-suite runs and 0 in 40 of its own group, 0 in 8 whole-suite runs after. Neither has ever
failed CI, so this is a devbox-visible fix rather than a red build. It stays honest: a real owner
holds for life and loses every retry.

**Follow-ups** — the backlog row that recorded the second one is deleted.
<!-- SECTION:FINAL_SUMMARY:END -->
