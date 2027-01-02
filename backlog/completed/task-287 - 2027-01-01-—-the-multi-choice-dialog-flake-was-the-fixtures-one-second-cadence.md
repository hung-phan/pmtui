---
id: TASK-287
title: >-
  2027-01-01 — the multi-choice dialog flake was the fixture's one-second
  cadence
status: Done
assignee: []
created_date: '2027-01-02T11:05:48Z'
labels:
  - journal
dependencies: []
ordinal: 287000
workflow_history:
  - at: '2027-01-02T11:05:49Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The oldest real-tmux flake now has a mechanism. Several copies of the test at once reproduce it, and
a trace showed pmd reading the answered dialog again one second later, half redrawn. Load and macOS
were both suspects because both make the redraw slower. The fix is the test's cadence.

A first version changed the product, and its own unit test showed that the product does not read the
pane that soon. One other failure is NOT explained: once, under load,
`supervisor_answers_from_the_goal_over_real_tmux` found only the shortened form of the decider's
reason in what the worker received. It then passed 24 of 24.
→ `docs/decisions.md`, "the dialog test runs at a cadence the product sets".
<!-- SECTION:FINAL_SUMMARY:END -->
