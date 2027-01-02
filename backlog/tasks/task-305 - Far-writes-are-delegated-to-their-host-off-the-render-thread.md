---
id: TASK-305
title: Far writes are delegated to their host, off the render thread
status: Done
assignee: []
created_date: '2027-01-02T12:03:40Z'
labels:
  - milestone
dependencies: []
ordinal: 4000
workflow_history:
  - at: '2027-01-02T12:03:41Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Every write to a far row is performed by that host's own pmtui under its own lease and dispatched off the render thread, so a slow host no longer freezes keys or the goal field. A lost ssh reply reports that the write may have landed rather than failing, and --op-id and --expect make a retry safe.
<!-- SECTION:FINAL_SUMMARY:END -->
