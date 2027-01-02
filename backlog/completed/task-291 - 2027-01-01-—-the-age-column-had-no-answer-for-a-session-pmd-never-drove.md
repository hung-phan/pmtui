---
id: TASK-291
title: 2027-01-01 — the age column had no answer for a session pmd never drove
status: Done
assignee: []
created_date: '2027-01-02T11:05:52Z'
labels:
  - journal
dependencies: []
ordinal: 291000
workflow_history:
  - at: '2027-01-02T11:05:53Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Reported from the human's own dashboard. The column was right wherever it had data — every
week-value matched the real `updated_at` — and drew `—` for six rows, each of which had a session
directory and no `state.json`. Two of the six were enabled with live terminals. The age came from
the ledger alone, and only pmd writes that.

It is now the newer of the terminal's own `#{session_activity}` and the ledger, asked once per
refresh rather than per row. The comment above the cell had described this design all along and
named an `observed_at` fallback that never existed.
→ `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".
<!-- SECTION:FINAL_SUMMARY:END -->
