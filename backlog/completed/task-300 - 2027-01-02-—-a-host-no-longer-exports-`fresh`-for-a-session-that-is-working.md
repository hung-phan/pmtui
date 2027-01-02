---
id: TASK-300
title: 2027-01-02 — a host no longer exports `fresh` for a session that is working
status: Done
assignee: []
created_date: '2027-01-02T11:06:01Z'
labels:
  - journal
dependencies: []
ordinal: 300000
workflow_history:
  - at: '2027-01-02T11:06:02Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Reported from the human's laptop and located by their own second observation: *"when i run pmtui
remotely it shows correct. when i view from mac, it display idle"*. Both machines were on v0.5.12, so
the stale binary I first blamed was not it.

This repository's own session, mid-turn, exported `state: "fresh"` beside `working: true`. A
receiving dashboard draws its glyph from one field and its word from the other, so the row reported a
turn and no turn at once.

The cause was mine and recent: widening the dashboard's correction to cover `Fresh` was the right
change, and reverting `message_cli.rs` wholesale to clear a separate regression took the widening
with it. The listing's gate now fires on `Fresh` too, and keeps its own `Some(true)` pane test —
`None` means the opposite on that surface.

Two tests, both mutation-checked: one fails when the gate narrows again, the other when it adopts
the dashboard's reading, which is the regression `pmtui-codex` measured.
→ `docs/decisions.md`, "a host exports one answer about a session, not two".
<!-- SECTION:FINAL_SUMMARY:END -->
