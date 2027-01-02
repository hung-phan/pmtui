---
id: TASK-150
title: 2026-12-20 — the batch guarantee is proved at a real pane
status: Done
assignee: []
created_date: '2027-01-02T11:03:28Z'
labels:
  - journal
dependencies: []
ordinal: 150000
workflow_history:
  - at: '2027-01-02T11:03:29Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `tests/integration/job_scheduler.rs` gains
`one_marker_with_two_decisions_is_delivered_once_with_both_answers` and a
`two_stop_reporting_claude_stub` that records every line the agent receives.

**Why** — the guarantee had no end-to-end cover. `job_engine/tests/stops.rs:94` pins it against a
seeded ledger and a `FakeDriver`, which proves what the scheduler believed it sent and nothing about
what reached the agent. The four hidden-decision bugs in #189 were all caught by a peer reading the
diff; that is luck, not coverage.

**Evidence** — passes against real tmux in 9.43s. MUTATION-VERIFIED end to end: disabling the
`still_blocking` hold in `on_blocked` makes the agent receive 2 deliveries instead of 1, and the test
fails on the count taken from the agent's own transcript.

A REVIEW FOUND THREE WEAKNESSES IN THE FIRST VERSION OF THIS TEST, all fixed. It counted the
preamble anywhere in a line rather than at line start, so quoted text could inflate the count; it
asserted both answers appeared ANYWHERE in the transcript, which would also pass if they had arrived
in two separate nudges, and now splits out the second delivery and checks that delivery's own bytes;
and run with tmux absent from `PATH` it printed "skipping", exited 0 and reported "1 passed" — a
green result measuring nothing, for the one test that exists because the layer below measured
nothing. It now fails instead of skipping.

**Follow-ups** — the DASHBOARD half of the deleted backlog row is restored: this test reads stop ids
off the ledger and appends answers directly, so it never drives the dashboard's selection and
submission, and the normal answer path answers the first displayed stop.
<!-- SECTION:FINAL_SUMMARY:END -->
