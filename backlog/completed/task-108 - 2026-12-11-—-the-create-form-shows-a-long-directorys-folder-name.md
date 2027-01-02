---
id: TASK-108
title: 2026-12-11 — the create form shows a long directory's folder name
status: Done
assignee: []
created_date: '2027-01-02T11:02:46Z'
labels:
  - journal
dependencies: []
ordinal: 108000
workflow_history:
  - at: '2027-01-02T11:02:47Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render/create.rs`: an unfocused Directory value is cut from the left.

**Why** — the gallery's New task form cut `/private/var/folders/…` at its end, hiding the folder.

**Evidence** — a new create-form test, red on revert; the gallery at 80x24 and 100x28. An
independent review found nothing serious; its suggestion to drop `truncate_left`'s `…` at a zero
budget was declined, because `tests/display.rs` pins that marker on purpose.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
