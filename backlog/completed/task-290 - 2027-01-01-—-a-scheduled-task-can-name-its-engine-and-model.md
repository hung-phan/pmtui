---
id: TASK-290
title: 2027-01-01 — a scheduled task can name its engine and model
status: Done
assignee: []
created_date: '2027-01-02T11:05:51Z'
labels:
  - journal
dependencies: []
ordinal: 290000
workflow_history:
  - at: '2027-01-02T11:05:52Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Asked for by the human. The gap was two lines wide: `SpawnArgs` has always carried `agent` and
`model`, and `pmtui spawn` has always exposed the flags, but `scheduler::fire` built its request
with neither. `schedule --create` and `--edit` now take `--agent` and `--model`, parsed by spawn's
own function so the two surfaces cannot drift.

The serde attributes had to go on `Wire`, not on `ScheduleEntry`: the struct routes through
`#[serde(from/into)]`, so a field attribute on it is inert, and the naive version would have written
`"agent": null` into every schedules file. A subagent implementing this found that and said so.
The Scheduler view still has no field for either, and four documents say so.
→ `docs/decisions.md`, "a scheduled task names its engine, through the flags a spawned job already
has".
<!-- SECTION:FINAL_SUMMARY:END -->
