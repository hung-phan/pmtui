---
id: TASK-277
title: >-
  2027-01-01 — the journals now merge by union, because four hand resolutions
  was three too many
status: Done
assignee: []
created_date: '2027-01-02T11:05:38Z'
labels:
  - journal
dependencies: []
ordinal: 277000
workflow_history:
  - at: '2027-01-02T11:05:39Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Both journals are newest-first, so every PR that adds an entry collides with every other one that
did: four resolutions in one day, all mechanically identical, and one of them emptied both files.
Both charters forbid rewriting a landed entry, so the only thing either side can have done is
insert — which is what git's `union` driver is for.

Proved in a scratch repository reproducing the real collision: union keeps both entries in order
where the default driver conflicts. It does drop the blank line before an incoming heading, so one
seam needs tidying after such a merge; that is the whole cost.
→ `docs/decisions.md`, "an append-only journal has no merge conflict to settle".
<!-- SECTION:FINAL_SUMMARY:END -->
