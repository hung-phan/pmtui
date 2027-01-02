---
id: TASK-296
title: 2027-01-02 — a working Standard session no longer reads idle
status: Done
assignee: []
created_date: '2027-01-02T11:05:57Z'
labels:
  - journal
dependencies: []
ordinal: 296000
workflow_history:
  - at: '2027-01-02T11:05:58Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The human, straight after choosing the word: *"i feel fresh is currently show the working session
too"*. Right, and a spec violation rather than a gap — `docs/SPEC.md` already said a working terminal
sets the state the dashboard shows on a row the supervisor does not drive.

`refresh`'s override fired only when the recorded posture NEEDED ATTENTION, so it fixed a stale
`needs you` and missed a stale `fresh`. On an undriven row nothing advances the ledger, so the two
are equally frozen. The condition is now the pure `live_work_outranks_the_record` and includes
`Fresh`.

Measured against a control on a real dashboard, with one Standard row and a pane printing every
100ms: the old gate drew `idle` with an `○` glyph, the new one draws `working` with `●`. The glyph
was wrong too — `status_category` reads the posture — so a working session sorted as idle.

Four tests on the predicate, one mutation-checked.
→ `docs/decisions.md`, "a frozen Fresh is as stale as a frozen needs you".
<!-- SECTION:FINAL_SUMMARY:END -->
