---
id: TASK-121
title: 2026-12-18 — an overlay key-label fix, tried and reverted
status: Done
assignee: []
created_date: '2027-01-02T11:02:59Z'
labels:
  - journal
dependencies: []
ordinal: 121000
workflow_history:
  - at: '2027-01-02T11:03:00Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What happened** — the UI gallery at 80x24 showed the composer's keybar key-only
(`Enter · ^X^E · ^X^D · Esc`) beside an idle status. A fix that kept the labels and truncated any
non-failure status passed its test and the gallery, and the independent review then showed it cut
the composer's own refusals ("attached there — type it in that pane") to 13 columns. Reverted; the
finding and what a real fix needs are in `docs/decisions.md`.

**Also looked at, not changed** — the preview says "pmd is starting the agent" for about ten seconds
after pmd is down (the four-sample down streak, deliberate); the gallery runs without pmd, which a
real dashboard never does.
<!-- SECTION:FINAL_SUMMARY:END -->
