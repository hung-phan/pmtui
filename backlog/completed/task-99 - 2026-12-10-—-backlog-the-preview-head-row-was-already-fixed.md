---
id: TASK-99
title: '2026-12-10 — backlog: the preview head row was already fixed'
status: Done
assignee: []
created_date: '2027-01-02T11:02:37Z'
labels:
  - journal
dependencies: []
ordinal: 99000
workflow_history:
  - at: '2027-01-02T11:02:38Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — deleted the review-backlog row "the preview head has no shedding rule and is
cut mid-word". #109 fixed it ("The preview head has a width budget, and the mode is offered
first" in `docs/decisions.md`), and the row was left behind.

**Evidence** — `scripts/pmtui-dogfood.sh --sizes 80x24,100x28,120x32`:
- 80: `◐ needs you · control pmd · ⧗ waiting 3m · 1 decision · claude · autopilot`
- 100: `◐ needs you · control pmd · ⧗ waiting 3m · autopilot`
- 120: `◐ needs you · control pmd · ⧗ waiting 3m · 1 decision · autopilot`

The mode shows at every size, and nothing is cut mid-word.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
