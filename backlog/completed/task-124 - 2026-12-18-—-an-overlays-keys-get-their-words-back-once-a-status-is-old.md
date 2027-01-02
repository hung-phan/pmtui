---
id: TASK-124
title: 2026-12-18 — an overlay's keys get their words back once a status is old
status: Done
assignee: []
created_date: '2027-01-02T11:03:02Z'
labels:
  - journal
dependencies: []
ordinal: 124000
workflow_history:
  - at: '2027-01-02T11:03:03Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — in an editor or dialog, a non-failure status that has stood 15s is truncated so
the keybar keeps its words; a fresh status or any failure keeps its room. The fix the reverted
attempt below asked for, done by age rather than by stamping every status write.

**Evidence** — a unit test (fresh keeps room, aged yields, failure keeps room), red with the age
rule disabled; live at 80x24 the composer went from `Enter · ^X^E · ^X^D · Esc   name unchanged` to
`Enter Send · ^X^E Editor · ^X^D Clear · Esc Keep draft   name unchang…` 15s later.
<!-- SECTION:FINAL_SUMMARY:END -->
