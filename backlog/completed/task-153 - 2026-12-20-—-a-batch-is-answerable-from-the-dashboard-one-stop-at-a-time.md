---
id: TASK-153
title: 2026-12-20 — a batch is answerable from the dashboard one stop at a time
status: Done
assignee: []
created_date: '2027-01-02T11:03:32Z'
labels:
  - journal
dependencies: []
ordinal: 153000
workflow_history:
  - at: '2027-01-02T11:03:32Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/tests/answering.rs` gains
`both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn`. No product change.

**Why** — the remaining half of the batch cover: the scheduler-level and real-pane tests both read
stop ids off the ledger, so nothing proved a PERSON can answer both stops of a batch. Since only a
pmd tick retires an answered stop, the worry was a UI deadlock where `s` keeps re-offering the first
question.

**Evidence** — there is no deadlock. The test drives the real sequence: the first `s` targets stop-a
and writes its answer; while both are open a second `s` offers stop-a AGAIN; once the scheduler
retires stop-a the next `s` targets stop-b, and both answers reach one inbox with the prose the human
typed. Mutation-verified: targeting `stops.last()` reddens it. 26 `answering` tests pass.

I ALSO DROVE THE REAL DASHBOARD UNDER TMUX FIRST, which is how I learned the row must have a LIVE
terminal before open stops surface at all — a seeded ledger with two stops on an offline row renders
`fresh` and "pmd is starting the agent", not `needs you`. I stopped there rather than keep rebuilding
a hand-written ledger fixture, because the decisive question was cheap at the unit level where a
known-good fixture already exists.

**Follow-ups** — the backlog row is REPLACED rather than ticked, because the real gap is narrower and
different from what it claimed: nothing tells a person a SECOND decision is waiting. The count is
already in `view.stops.len()`, so it is a rendering question.
<!-- SECTION:FINAL_SUMMARY:END -->
