---
id: TASK-252
title: 2026-12-31 — the search bound was the defect, not its size
status: Done
assignee: []
created_date: '2027-01-02T11:05:12Z'
labels:
  - journal
dependencies: []
ordinal: 252000
workflow_history:
  - at: '2027-01-02T11:05:13Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Third `pmtui-codex` round on the cron branch. `0 0 29 feb */7` is leap-day Sundays, and its
consecutive occurrences are 10,227 days apart — past an eight-year bound, so both finders answered
`None` and the tab drew `?`.

- `SEARCH_DAYS` is now 146,097, one Gregorian cycle, which is a COMPLETE bound rather than a third
  guess fitted to the latest failing case.
- `Cron::scan` skips an excluded month whole, which is what keeps that span cheap: 0.1us for
  `0 9 * * *`, 3.6us for the leap-day Sundays, 216us for a rule that can never match.
- Both finders saturate at the integer extremes instead of panicking in debug.

Five mutations, each killing a test, and this time the mutation harness ASSERTS ITS PATCH APPLIED —
last round two probes reported "not caught" when the patch had silently missed fmt-reflowed text.
→ `docs/decisions.md`, "the occurrence search is bounded by the Gregorian cycle, not by a guess".
<!-- SECTION:FINAL_SUMMARY:END -->
