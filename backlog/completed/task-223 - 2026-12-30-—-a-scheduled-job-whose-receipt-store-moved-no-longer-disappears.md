---
id: TASK-223
title: 2026-12-30 — a scheduled job whose receipt store moved no longer disappears
status: Done
assignee: []
created_date: '2027-01-02T11:04:43Z'
labels:
  - journal
dependencies: []
ordinal: 223000
workflow_history:
  - at: '2027-01-02T11:04:44Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `finish_job_row` keeps the row, log and checkout of a parentless launch whose
destination holds neither its receipt nor its request, instead of retiring it. A named parent that
genuinely left the list still retires.

**Why** — the last open row of "what a job is NOT checked against". Retiring read the absence as
"nobody is waiting", which is true for a removed parent and false for a scheduled task.
→ `docs/decisions.md`, "a parentless job with no destination is kept, not retired".

**Evidence** — it took two readings. `pmtui-codex` reported the loss; four instrumented runs of mine
showed the replacement holding the receipt and NOTHING lost, so I reverted my guard and asked it to
re-run. It then reproduced both outcomes twice each and named the discriminator: `launch.outcome`.
`None` — before readiness finishes — keeps `SpawnJob.dir` live, so a replaced store receives the
answer; `Ready` re-derives the destination from the row and the files, finds neither, and retires.
My first test waited for the CHECKOUT, which arrives long before readiness, so it pinned the safe
timing and reported the defect absent. BOTH timings are now tests. The guard is mutation-checked:
removed, the row vanishes and the test fails.

**Follow-ups** — a stale `ready` receipt survives in a store nobody restores. That is a tombstone,
not a loss, and it is not worth a migration to clear.
<!-- SECTION:FINAL_SUMMARY:END -->
