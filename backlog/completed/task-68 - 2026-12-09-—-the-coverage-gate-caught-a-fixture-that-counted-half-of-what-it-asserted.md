---
id: TASK-68
title: >-
  2026-12-09 — the coverage gate caught a fixture that counted half of what it
  asserted
status: Done
assignee: []
created_date: '2027-01-02T11:02:06Z'
labels:
  - journal
dependencies: []
ordinal: 68000
workflow_history:
  - at: '2027-01-02T11:02:07Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `remote_gates`' stub audit document carries one decision-kind
`AutopilotEvent` beside its decider run, and the test asserts `2 audit rows` rather than `1`.

**Why** — CI's `tests` job (the per-file coverage gate) failed on
`bin/pmtui/app/decisions.rs` at `functions=66.7%`: three functions, one never called. The missing
one was the closure counting far DECISION EVENTS toward the status, and it was never called because
the fixture's `autopilot_events` was empty. So the old assertion (`1 audit row`) would have passed
whether the remote arm counted far events or dropped them — the gate found a test asserting half of
what it claimed, which is the whole point of a function-level bar.

**Evidence** — 1492 bin tests, fmt. `real-tmux` passed on CI this run, so the live-agent flake did
not recur there. The local gate CANNOT run on this laptop (`failed to find llvm-tools-preview`),
which is why CI is the only authority for this number here.
<!-- SECTION:FINAL_SUMMARY:END -->
