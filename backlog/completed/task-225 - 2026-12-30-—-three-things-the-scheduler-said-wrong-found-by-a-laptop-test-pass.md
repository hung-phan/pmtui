---
id: TASK-225
title: >-
  2026-12-30 — three things the scheduler said wrong, found by a laptop test
  pass
status: Done
assignee: []
created_date: '2027-01-02T11:04:45Z'
labels:
  - journal
dependencies: []
ordinal: 225000
workflow_history:
  - at: '2027-01-02T11:04:46Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `refresh` asks the server a row NAMES about that row, through the new free
`scheduled_job_socket` in `app/spawn_harvest.rs`, which `scheduled_job_server` now also calls;
`pmtui schedule` names a missing supervisor in `detail`, not only in `--json`'s `pmd_ready`; and the
scheduler tab's empty line counts only the machines that answered, while the pane title still names
the fleet.

**Why** — a far host ran the four scheduler items from its own laptop against `main` `3084109`. All
four PASSED, and it reported three smaller defects on the way: a running scheduled job drawing
`offline` under `0 running · 1 idle` while `d` warned the agent was live, a create with no pmd
printing only `scheduled daily at 23:59` and exiting 0, and `no scheduled tasks on this machine and
deadhost` one line above `its tasks are unknown`.

**Evidence** — `cargo test` 1892 passed / 0 failed on the bins. Each fix removed in turn kills its
own test and nothing else: the liveness test fails on `ready`, the CLI test on
`sched-op-1: scheduled daily at 09:00`, and the empty-view test prints the contradictory frame
verbatim. The first pass of the CLI note keyed on `any_enabled` and appended "nothing fires it" to a
DELETE; `a_delete_that_matches_what_was_seen_removes_the_task` caught it, and the note now keys on
the task the verb wrote. Full gates below.

**Follow-ups** — the Remove confirmation still says "The agent is still live" about every row,
offline ones included; it renders from `Confirmable` and an id with no view. Backlogged rather than
fixed, because it is pre-existing and not the scheduler's. The far host did not test version skew,
an ssh drop mid-write, or a second day's run, and offered the ssh drop.
<!-- SECTION:FINAL_SUMMARY:END -->
