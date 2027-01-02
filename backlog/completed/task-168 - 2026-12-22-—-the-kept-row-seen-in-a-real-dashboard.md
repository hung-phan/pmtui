---
id: TASK-168
title: 2026-12-22 — the kept row, seen in a real dashboard
status: Done
assignee: []
created_date: '2027-01-02T11:03:47Z'
labels:
  - journal
dependencies: []
ordinal: 168000
workflow_history:
  - at: '2027-01-02T11:03:48Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the kept-row status says its reason before the headline, and the harvest now also
writes a durable note naming `d`. A comment near `job_wrapper_finished` records that three of the
four done-signal states count as finished THERE only because `Running` has already returned.

**Why now** — the split landed with its reason in a trailing parenthesis, which a real 100-column
dashboard cuts mid-sentence, and nothing else on screen or in the log said why a `finished` row would
not go away. The status line is the next keystroke's to overwrite; this row persists until a server
answers or a person clears it.

**What was measured** — the whole path run against REAL tmux and a real `pmtui`: a scratch registry
whose row records a socket with no server, so `liveness` answers from an actual
`error connecting to …` rather than a fake. The parent's receipt went to `done` carrying the real
summary, the row stayed and was disabled, and `job.done` and `job.log` were kept. The first attempt
also proved a path nobody had exercised deliberately: a non-UUID request id made the receipt write
fail, and the harvest reported it and kept the row and log rather than losing the result.

**Follow-ups** — the server-incarnation change, with `pmtui-codex`'s remedy and its warning that
`list-sessions` emits zero lines on a live EMPTY server, so the identity cannot ride on a per-row
format.
<!-- SECTION:FINAL_SUMMARY:END -->
