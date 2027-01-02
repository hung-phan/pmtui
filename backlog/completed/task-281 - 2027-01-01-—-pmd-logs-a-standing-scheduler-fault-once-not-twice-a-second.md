---
id: TASK-281
title: 2027-01-01 — pmd logs a standing scheduler fault once, not twice a second
status: Done
assignee: []
created_date: '2027-01-02T11:05:42Z'
labels:
  - journal
dependencies: []
ordinal: 281000
workflow_history:
  - at: '2027-01-02T11:05:43Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Found while running a real 0.5.2 pmd on a schedules file that holds a non-daily rule. It could not
read the list, fired nothing, and repeated the same line on every 500ms sweep. `7f9bc4b` did the same
on a malformed file: 39 lines in 20 seconds. pmd now skips a problem that the previous sweep already
reported, and reports it again if it clears and returns.
→ `docs/decisions.md`, "a standing scheduler fault is logged once".
<!-- SECTION:FINAL_SUMMARY:END -->
