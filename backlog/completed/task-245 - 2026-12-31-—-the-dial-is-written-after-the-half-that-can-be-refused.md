---
id: TASK-245
title: 2026-12-31 — the dial is written after the half that can be refused
status: Done
assignee: []
created_date: '2027-01-02T11:05:05Z'
labels:
  - journal
dependencies: []
ordinal: 245000
workflow_history:
  - at: '2027-01-02T11:05:06Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `set_tier` in `src/bin/pmtui/session_ops.rs` writes `config.json` after
`set_enabled` rather than before.

**Why** — a contended registry lease returned through `set_enabled`'s `?` with the dial already on
disk, leaving autopilot set on a row that was still `enabled:false`. Nothing drives such a row and
nothing says so.

**Evidence** — `a_contended_registry_leaves_the_dial_where_it_was` holds the real write lock and
asserts the refusal is retryable, the config is absent and the row is still paused; it FAILS on the
old order at the dial assertion (verified by restoring it). A second test pins the case the reorder
must not drop: an already-Autopilot paused row still gets its pause lifted.

**Follow-ups** — none. The remaining partial state is `enabled:true` with a Standard dial, which is
a running session its human drives.
<!-- SECTION:FINAL_SUMMARY:END -->
