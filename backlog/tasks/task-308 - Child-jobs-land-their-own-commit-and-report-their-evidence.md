---
id: TASK-308
title: Child jobs land their own commit and report their evidence
status: Done
assignee: []
created_date: '2027-01-02T12:03:43Z'
labels:
  - milestone
dependencies: []
ordinal: 7000
workflow_history:
  - at: '2027-01-02T12:03:44Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A worktree child commits on its branch and lands it on the branch named at launch, so no coordinator merges by hand, and a landed branch is deleted with its row. Each child can write a detail field naming the check it ran, what it observed and the artifact holding it, and spawn --status says why a request waits, including unclaimed, plus each child's branch, commit and touched files. Detail is the child's own account and nothing verifies it.
<!-- SECTION:FINAL_SUMMARY:END -->
