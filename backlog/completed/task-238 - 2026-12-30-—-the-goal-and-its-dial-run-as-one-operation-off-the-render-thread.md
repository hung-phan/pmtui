---
id: TASK-238
title: 2026-12-30 — the goal and its dial run as one operation off the render thread
status: Done
assignee: []
created_date: '2027-01-02T11:04:58Z'
labels:
  - journal
dependencies: []
ordinal: 238000
workflow_history:
  - at: '2027-01-02T11:04:59Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `dispatch_goal_then_tier` runs both stages in one worker under one session slot;
`goal_outcome` and `tier_outcome` compose every sentence; `run_verb_with_start_pmd_fallback` is now one
shared definition of the compatibility retry. `submit_remote_goal` is four lines.

**Why** — the last pair of delegated writes still blocking the render thread, and the one whose
ordering could not be expressed as two chained dispatches.

**Evidence** — five mutations. THREE SURVIVED FIRST and each exposed a missing test, which is the
whole value of the exercise: arming the dial after a REFUSED goal (my test asserted the status, and a
stub that refuses everything refuses the wrongly-sent dial too — so the assertion had to move to the
WIRE); arming it after an UNKNOWN goal (a separate case, because the wording differs); and reporting
an empty goal as "saved" rather than "kept". The retry extraction landed separately and changed no
test. 1925 bin tests, coverage, real tmux.

**Reviewed by `pmtui-codex`, which confirmed the unknown-goal call and found three more** — the
refused-dial wording overclaimed ("autopilot is NOT on" is not something the exit code can support,
and it measured a refused write that had already set the dial); the GOAL field still lost its typed
text on an immediate refusal, which I had fixed for the directive and rename fields in the same
change and missed here; and a tier write that exits 0 can carry "— but pmd could not be started",
which the composed receipt discarded. All three fixed with tests.

**Follow-ups** — two new backlog rows: the pre-existing partial tier write (`config.json` is written
before the resume that can fail), and `remove`'s prerequisite. `pmtui-codex` answered the question I
took to it BEFORE writing: `remove` may go off-thread, but only once the wire carries the identity the
human confirmed and the far side checks it before the kill. That shares the identity work with the
`session --message` row, so the two land together. `restart` and `fork` are next.
<!-- SECTION:FINAL_SUMMARY:END -->
