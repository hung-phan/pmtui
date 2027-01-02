---
id: TASK-292
title: 2027-01-01 — the Scheduler form gets its Agent and Model rows
status: Done
assignee: []
created_date: '2027-01-02T11:05:53Z'
labels:
  - journal
dependencies: []
ordinal: 292000
workflow_history:
  - at: '2027-01-02T11:05:54Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Two stepped rows under Task, and the four documents that said the view had no field for either now
say what it does. `(default)` is a value rather than a blank, because a request with no engine takes
the spawn path's fallback; the Model row cannot move until an engine is named, since a catalog is
per-engine.

A delegated edit refuses to put either back to `(default)`, naming the limit: `--edit` reads an
absent flag as "leave it alone", so there is no command that clears one, and sending nothing would
report a save that did not happen.

Ten unit tests, three of which die when the create arm writes `None` again, plus a real dashboard
on a scratch socket: the rows drew from the live model catalog and the saved file carried both keys.
→ `docs/decisions.md`, "the Scheduler form names the engine and the model".
<!-- SECTION:FINAL_SUMMARY:END -->
