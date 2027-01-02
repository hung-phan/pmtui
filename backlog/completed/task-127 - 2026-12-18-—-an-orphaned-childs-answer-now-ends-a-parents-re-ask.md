---
id: TASK-127
title: 2026-12-18 — an orphaned child's answer now ends a parent's re-ask
status: Done
assignee: []
created_date: '2027-01-02T11:03:05Z'
labels:
  - journal
dependencies: []
ordinal: 127000
workflow_history:
  - at: '2027-01-02T11:03:06Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the orphan sweep (#146) answers `ended_without_result` (`job_failed`), not
`outcome_unknown`.

**Why** — my #146 fixed `--status` but not the dispatch form: `outcome_unknown` is not an answer
there, so a coordinator re-asking about the dead child got `in_progress`, exit 3, for ever. Found
reading the agent-facing help, which lists every state but that one.

**Evidence** — a test through `spawn_cli`'s dispatch path (3 for `outcome_unknown`, 1 for
`ended_without_result`), and the sweep's own tests now assert the final state.
<!-- SECTION:FINAL_SUMMARY:END -->
