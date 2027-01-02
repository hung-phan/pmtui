---
id: TASK-122
title: 2026-12-18 — a finished job stops reading "paused"
status: Done
assignee: []
created_date: '2027-01-02T11:03:00Z'
labels:
  - journal
dependencies: []
ordinal: 122000
workflow_history:
  - at: '2027-01-02T11:03:01Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a finished job's list row and preview head say `finished` and its Board card
`FINISHED`, local or far.

**Evidence** — a scratch dashboard with a disabled job row showed `paused` in all three places, and
`finished`/`FINISHED` after the change; the existing finished-job test now asserts the row, the head
and the Board card.
<!-- SECTION:FINAL_SUMMARY:END -->
