---
id: TASK-103
title: 2026-12-10 — a remote pane too large to read says so
status: Done
assignee: []
created_date: '2027-01-02T11:02:41Z'
labels:
  - journal
dependencies: []
ordinal: 103000
workflow_history:
  - at: '2027-01-02T11:02:42Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/remote/fleet.rs` adds `Capture::TooLarge` and a slot flag; the preview
(`render/preview/mod.rs`) says `the pane is too large to read from its host`. GUIDE says so too;
the backlog row is deleted.

**Why** — an over-bound pane looked like a host that never answered, or showed a stale screen.

**Evidence** — three new tests; the capture and render ones each fail on a revert. A real pmtui
against a stub `ssh` showed the message, recovered when the pane fit, and showed it again.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
