---
id: TASK-231
title: 2026-12-30 — the Scheduler's keys stop waiting for ssh
status: Done
assignee: []
created_date: '2027-01-02T11:04:51Z'
labels:
  - journal
dependencies: []
ordinal: 231000
workflow_history:
  - at: '2027-01-02T11:04:52Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `dispatch_schedule` + `drain_sent_schedules` in `app/schedule.rs`: a delegated
schedule write goes out under a `WriteKey` of `(ssh target, registry, kind, id)` and answers on its
own thread, with a tag per submission, a recorded landing spot for the cursor, and a refusal for a
second submit to the same key. New `SpawnWrite` seam on `App`. The five delegated call sites in
`remote_ops.rs` still run inline.

**Why** — measured at 40.2 s for an `Esc` after `Enter` with ssh stalled 40 s. Taken on the
supervisor's decision after I had deferred it.

**Evidence** — all 7 test blocks green. Three new tests cover the behaviours the review named, and
the two guards are mutation-checked. The tests use the spawn seam rather than waiting on a thread:
one runs writes inline, one holds them to inspect the in-flight state. Full gates below.

**Follow-ups** — the other five delegated verbs are still inline, and each needs its own duplicate
rejection before it moves; `session --message` types two turns on a duplicate, so it is the one that
most needs the gate. The remote audit and steering reads at `remote_ops.rs:397,451` are also inline
and are their own row.
<!-- SECTION:FINAL_SUMMARY:END -->
