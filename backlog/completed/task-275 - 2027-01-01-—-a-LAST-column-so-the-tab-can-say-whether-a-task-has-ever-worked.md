---
id: TASK-275
title: 2027-01-01 — a LAST column, so the tab can say whether a task has ever worked
status: Done
assignee: []
created_date: '2027-01-02T11:05:36Z'
labels:
  - journal
dependencies: []
ordinal: 275000
workflow_history:
  - at: '2027-01-02T11:05:37Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Answers the limit the entry below states. That change reads a finished far job's transcript, and a
job that SUCCEEDS retires — deleting its row and its `job.log` — so for a nightly task that works
there was nothing to read on any machine. The tab could say when a task runs NEXT and never whether
it had ever run.

The receipt outlives the row. `scheduler::last_run` finds it BY NAME: `occurrence_id_for` derives
the request id from `(entry id, occurrence)`, the same derivation the supervisor publishes under,
and `fired_at` records the occurrence each entry last spent. One file read per task. Scanning and
matching `session.spawned_by` was the alternative and is rejected — `session` is `None` until a
child launches, so it cannot attribute a run that failed BEFORE launching, which is the one a human
most wants to see.

It travels in a parallel `last_runs` map on `schedule --list`, never as a field on `ScheduleEntry`:
that struct is the on-disk shape and `--edit --expect` compares it verbatim, so an added field
would refuse every optimistic edit against an older host. The remote half came free, because the
dashboard already pulls each far host's listing — no new verb and no new round trip.

A far summary is another machine's agent text in a column on this terminal, so it is clamped and
stripped like the job transcript, and a run whose entry the answer did not carry is dropped so the
map cannot outgrow the list.

The tests go through the real read path rather than a seam, so they prove the receipt is FOUND and
not merely that a column can draw a struct handed to it.
→ `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
<!-- SECTION:FINAL_SUMMARY:END -->
