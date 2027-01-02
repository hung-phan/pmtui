---
id: TASK-244
title: 2026-12-31 — one stub script, two stubs, one live reader
status: Done
assignee: []
created_date: '2027-01-02T11:05:04Z'
labels:
  - journal
dependencies: []
ordinal: 244000
workflow_history:
  - at: '2027-01-02T11:05:05Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `stub_host` in `src/bin/pmtui/tests/schedule.rs` writes a UNIQUE script path per
call.

**Why** — `an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success`
failed intermittently in full runs and never in isolation. Every `stub_host` call wrote the same
`ssh-schedule` filename, and the test swaps one stub for another mid-test — so a far listing, which
runs on a THREAD, could exec the next phase's script, or a half-written one, and answer the first
phase with the second's document. Only a full run is slow enough for that thread to still be in
flight at the swap, which is exactly the shape the failure had.

**Evidence** — reproduced twice in three full runs before the change (the failing test named both
times), then nine consecutive clean full runs after it. Nine clean runs is not proof; it is one
mechanism removed, and the mechanism explains the isolation-passes/full-run-fails signature that the
flake always had.

**Follow-ups** — none. Any other test that re-stubs a host now gets its own path for free.
<!-- SECTION:FINAL_SUMMARY:END -->
