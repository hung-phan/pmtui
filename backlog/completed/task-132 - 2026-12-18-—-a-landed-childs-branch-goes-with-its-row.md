---
id: TASK-132
title: 2026-12-18 — a landed child's branch goes with its row
status: Done
assignee: []
created_date: '2027-01-02T11:03:10Z'
labels:
  - journal
dependencies: []
ordinal: 132000
workflow_history:
  - at: '2027-01-02T11:03:11Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/session_ops.rs`: after a job's worktree is pruned, its branch is
deleted with `worktree::drop_branch`, now `git branch -d`, so only a branch whose commits are on
HEAD goes. SPEC and GUIDE say so.

**Why** — found using the product: landed children left a `pm/*` branch each.

**Evidence** — `retiring_drops_a_landed_branch_and_keeps_an_unlanded_one` (fails on the old code,
which dropped nothing); `collect_reports_the_commit_and_its_files_then_prunes_clean` now checks an
unlanded branch survives `drop_branch`; the test also covers a detached HEAD (kept). Live: a
scratch conductor's child landed `neg` through a merge and its `pm/*` branch was gone after it
retired. An independent review found one loss path (a detached HEAD), now guarded.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
