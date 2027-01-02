---
id: TASK-259
title: 2026-12-31 — a lost answer no longer invites a duplicate session
status: Done
assignee: []
created_date: '2027-01-02T11:05:19Z'
labels:
  - journal
dependencies: []
ordinal: 259000
workflow_history:
  - at: '2027-01-02T11:05:20Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`submit_remote_create` used `run_delegated`, which discards `Unreached::after_spawn`, so an answer
lost AFTER the far create had already run was reported as "could not reach" — words that say nothing
happened — with the form handed back one Enter away from a second session. It now uses
`run_delegated_write` and splits the three answer classes: nothing ran (form back), link died (form
back, but the words say it may already exist), command ran and the answer was lost (form gone, read
the far list). Exit 0 with no parsable document is now a success without a name rather than
"needs a pmtui update" plus the form.

`pmtui-codex` found both on review of the create-slot design, before any of that code was written.
Three mutations pin the three endings.

→ `docs/decisions.md`, "a create that may have happened is not a create that failed".
<!-- SECTION:FINAL_SUMMARY:END -->
