---
id: TASK-260
title: 2026-12-31 — `n` on a far host leaves the render thread
status: Done
assignee: []
created_date: '2027-01-02T11:05:20Z'
labels:
  - journal
dependencies: []
ordinal: 260000
workflow_history:
  - at: '2027-01-02T11:05:21Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The last create path that blocked on ssh now dispatches. While it is out the form is READ-ONLY under
a submission tag, and `Esc` dismisses it; the drain closes, navigates and selects only while that
tag is still the open form's, so a late answer cannot act on a form the human opened afterwards. One
create in flight per `(ssh target, registry)`, keyed by a constant rather than the host label.

`pmtui-codex` specified the read-only rule, the fixed key and the tag on review of the first design,
which had the form editable and keyed on the label. Four mutations pin the result; one of them
passed at first because the test left the cursor off the Directory row, so the keystroke it sent
landed nowhere.

→ `docs/decisions.md`, "a far create holds its form read-only, under a submission tag".
<!-- SECTION:FINAL_SUMMARY:END -->
