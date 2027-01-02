---
id: TASK-285
title: 2027-01-01 — the decider never started on a Mac without coreutils
status: Done
assignee: []
created_date: '2027-01-02T11:05:46Z'
labels:
  - journal
dependencies: []
ordinal: 285000
workflow_history:
  - at: '2027-01-02T11:05:47Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Found while collecting the macOS runs that a backlog row asked for. Two real-tmux supervisor tests
failed every time, because that PATH had no `timeout`, and the consult named it as its program. A
stock Mac has none either. The consult now uses `timeout` where it exists and starts the engine
directly where it does not.
→ `docs/decisions.md`, "a consult starts on a machine with no `timeout`".
<!-- SECTION:FINAL_SUMMARY:END -->
