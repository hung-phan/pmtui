---
id: TASK-229
title: 2026-12-30 — a deleted scheduled task can no longer come back and fire
status: Done
assignee: []
created_date: '2027-01-02T11:04:49Z'
labels:
  - journal
dependencies: []
ordinal: 229000
workflow_history:
  - at: '2027-01-02T11:04:50Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Schedules` carries the ids a delete removed, bounded to the newest 64, and
`--create` refuses an id in that record. Five test literals gained the field; the integration ones
only showed up under `--all-targets`.

**Why** — `pmtui-codex` reproduced it while answering a question about async writes: create, delete,
then a delayed identical create puts the entry back, because the create's replay record is the entry
and a delete removes it. A resurrected task fires.

**Evidence** — `cargo test` green on all targets. Both guards mutation-checked: removing the
tombstone check resurrects the task, and removing the move-to-newest lets a repeated delete evict
the rest of the record. Full gates below.

**Follow-ups** — the async delegated-write work stays deferred, on the supervisor's decision; this
was its prerequisite. A count rather than a clock is a recorded shortcut with its upgrade condition.
<!-- SECTION:FINAL_SUMMARY:END -->
