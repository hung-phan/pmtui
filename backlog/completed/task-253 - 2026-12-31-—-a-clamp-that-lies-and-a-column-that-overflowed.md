---
id: TASK-253
title: 2026-12-31 — a clamp that lies, and a column that overflowed
status: Done
assignee: []
created_date: '2027-01-02T11:05:13Z'
labels:
  - journal
dependencies: []
ordinal: 253000
workflow_history:
  - at: '2027-01-02T11:05:14Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Fourth `pmtui-codex` round on the cron branch. Two things it tried to break held: no double-spend
across 41 paired `pmd --once` starts on one registry, and far rows with and without a host zone
render distinctly. Two defects:

- `cron::instant` saturated, which stopped last round's debug panic by returning a representable
  WRONG answer — `last_at_or_before` gave an instant 30,592s in the future. It now works in `i128`
  and converts with `try_from`, so an unrepresentable occurrence is `None`. The test asserts the
  direction contract over ten extreme instants and five offsets.
- `{next:<7}` is a minimum, not a cap, so a leap-day Sunday drew `00:00+1886` and displaced every
  column after it, clipping the folder at 128 and 80 columns. The marker is a bare `+` past nine
  days, and the column is padded to exactly its budget.

Verified by rendering both widths under real tmux, which is also where the fix was confirmed. One
mutation SURVIVED and is left that way on purpose: the defensive truncate is unreachable once the
marker is bounded, so no test can distinguish it, and the source says so rather than implying
coverage it does not have. → `docs/decisions.md`, "a clamp is a wrong answer, and a column width is
not a cap".
<!-- SECTION:FINAL_SUMMARY:END -->
