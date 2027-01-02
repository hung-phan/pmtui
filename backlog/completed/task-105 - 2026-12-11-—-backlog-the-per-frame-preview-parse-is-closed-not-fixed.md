---
id: TASK-105
title: '2026-12-11 — backlog: the per-frame preview parse is closed, not fixed'
status: Done
assignee: []
created_date: '2027-01-02T11:02:43Z'
labels:
  - journal
dependencies: []
ordinal: 105000
workflow_history:
  - at: '2027-01-02T11:02:44Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — deleted the review-backlog row "the render path re-parses the whole capture
per frame" and recorded why in `docs/decisions.md`.

**Evidence** — the row's own measurement: 31 µs a frame for realistic content. No code changed.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
