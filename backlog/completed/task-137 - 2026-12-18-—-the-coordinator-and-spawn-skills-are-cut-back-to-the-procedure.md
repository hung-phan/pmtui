---
id: TASK-137
title: 2026-12-18 — the coordinator and spawn skills are cut back to the procedure
status: Done
assignee: []
created_date: '2027-01-02T11:03:15Z'
labels:
  - journal
dependencies: []
ordinal: 137000
workflow_history:
  - at: '2027-01-02T11:03:16Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `skills/agent-manager-coordinator/SKILL.md` rewritten around a six-step wake
loop (1,803 → ~1,030 words); `skills/pmtui-spawn/SKILL.md` trimmed (1,638 → 1,392).

**Why** — the human asked for simple skills focused on the procedure.

**Evidence** — `cargo test --lib skills` 55/55; STE lint 0 hard on both. Live: a two-child
conductor on the trimmed text wrote `dispatched.md`, reported "cube queued, half queued" with no
guessed reason in a `monitoring` marker, planned to re-ask by id, and both children landed.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
