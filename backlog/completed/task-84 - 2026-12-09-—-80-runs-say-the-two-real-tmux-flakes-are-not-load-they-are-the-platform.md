---
id: TASK-84
title: >-
  2026-12-09 — 80 runs say the two real-tmux flakes are not load, they are the
  platform
status: Done
assignee: []
created_date: '2027-01-02T11:02:22Z'
labels:
  - journal
dependencies: []
ordinal: 84000
workflow_history:
  - at: '2027-01-02T11:02:23Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md`'s `job_scheduler.rs:1030` row gains a third
measurement, and its `Fix` line now sends the next measurement to the laptop instead of waiting for
an idle-machine failure that Linux will not produce. No source change.

**Why** — the entry below closed with "points at load but cannot rule out a low-rate race", and one
pass each cannot settle that. The row had also been left with "load" as its leading explanation
while its own last paragraph said to treat load as untested.

**Evidence** — on the devbox, each test run 20 times idle and 20 times under load, 80 runs total:
`supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` 20/20 idle and 20/20 loaded,
`autopilot_off_stops_the_nudges_without_killing_the_session` 20/20 idle and 20/20 loaded. Zero
failures. The loaded phase ran under 32 busy-loop shells; the 1-minute load average ramped from
10.04 at the start to 32.92 at the end, so it covered and passed the load ~20 of the failing laptop
run. NOT run: `stress -c 32` (not installed, so the load is CPU contention only, with no I/O or
memory pressure), and nothing on macOS, which is the one variable now left. One iteration included
a rebuild, because a skill-text edit landed in the tree mid-run; a rebuild delays an iteration and
does not change what the test then does.

**Follow-ups** — loop both tests 20 times at IDLE on the laptop. That is the measurement that
separates "macOS timing" from "narrower than either load or platform", and it cannot be taken from
Linux.
<!-- SECTION:FINAL_SUMMARY:END -->
