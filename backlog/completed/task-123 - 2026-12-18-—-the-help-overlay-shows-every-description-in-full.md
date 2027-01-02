---
id: TASK-123
title: 2026-12-18 — the help overlay shows every description in full
status: Done
assignee: []
created_date: '2027-01-02T11:03:01Z'
labels:
  - journal
dependencies: []
ordinal: 123000
workflow_history:
  - at: '2027-01-02T11:03:02Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `?` wraps a long key description under its own column instead of cutting it with
`…`; `i`'s help names `^X^R`, the key that rescinds, rather than `^X`.

**Evidence** — at 80x24, live, `a`, `p`, `r`, `s`, `i` and `v` each read in full on two rows. A test
asserts every word of every description reaches the overlay and every row fits, red with the
old renderer.
<!-- SECTION:FINAL_SUMMARY:END -->
