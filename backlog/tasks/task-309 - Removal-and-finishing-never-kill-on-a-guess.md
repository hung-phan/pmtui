---
id: TASK-309
title: Removal and finishing never kill on a guess
status: Done
assignee: []
created_date: '2027-01-02T12:03:44Z'
labels:
  - milestone
dependencies: []
ordinal: 8000
workflow_history:
  - at: '2027-01-02T12:03:45Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Each row and receipt records the tmux server its launch ran on, and a removal, finish or cancel acts only on that attested server, holding the registry write lease across the kill and every deletion. A kill that fails stops the removal, a receipt this build cannot parse holds the work rather than re-running it, and session --forget drops a row while making no claim about its child.
<!-- SECTION:FINAL_SUMMARY:END -->
