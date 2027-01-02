---
id: TASK-282
title: 2027-01-01 — a drain test asked for something the product never promised
status: Done
assignee: []
created_date: '2027-01-02T11:05:43Z'
labels:
  - journal
dependencies: []
ordinal: 282000
workflow_history:
  - at: '2027-01-02T11:05:44Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`a_drain_keeps_running_until_the_request_it_found_is_answered` asserted that `draining: ` was on the
status at a fixed twelfth frame. A completed launch writes its own line between refreshes and the
newest true statement wins, which is correct, so on macOS the test found the launch line instead —
2 of 3 runs, never on this devbox. It now writes that macOS line into the status directly and
asserts a later refresh replaces it, with the frame count read off `REFRESH_MS` and
`READINESS_GAP_MS` rather than guessed. Deleting the status write makes it fail, which is the half
the backlog row existed to protect. The Mac session closed the hunt at 0 failures in 10 full runs.
→ `docs/decisions.md`, "a drain does not own the status slot".
<!-- SECTION:FINAL_SUMMARY:END -->
