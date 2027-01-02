---
id: TASK-263
title: >-
  2026-12-31 — an adversarial review found six, and reversed two of the day's
  own decisions
status: Done
assignee: []
created_date: '2027-01-02T11:05:23Z'
labels:
  - journal
dependencies: []
ordinal: 263000
workflow_history:
  - at: '2027-01-02T11:05:24Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-codex` attacked the far-write model at `f2c50b2` with five probes against a real target CLI
and registry. All six reproduced here before anything changed.

The worst was pre-existing and destructive: a removal whose confirmation captured no token went out
UNGUARDED, because the guard asked the board snapshot whether the row has one — and a cache saying
"no token" is also what it says about a row whose replacement it has not polled yet. A replacement
session was removed.

Two of the day's own decisions were reversed. `p` no longer shortcuts a paused far row locally: the
view is a snapshot, so after a resume it refused a pause the human could not then perform. A create
answering 255 no longer returns the form: codex made a third session with one more Enter.

Both reversals were written-down decisions with stated reasons, and both failed the same way — the
cost of refusing was priced and the cost of proceeding was not. Mutation testing missed both,
because the tests encoded the same assumption as the code.

→ `docs/decisions.md`, "six findings from one adversarial review, and two of my own rules reversed".
<!-- SECTION:FINAL_SUMMARY:END -->
