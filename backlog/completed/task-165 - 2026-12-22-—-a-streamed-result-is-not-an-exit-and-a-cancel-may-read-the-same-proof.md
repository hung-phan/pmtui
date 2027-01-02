---
id: TASK-165
title: >-
  2026-12-22 — a streamed result is not an exit, and a cancel may read the same
  proof
status: Done
assignee: []
created_date: '2027-01-02T11:03:44Z'
labels:
  - journal
dependencies: []
ordinal: 165000
workflow_history:
  - at: '2027-01-02T11:03:45Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `job_reported_itself` became `job_wrapper_finished`: it parses the wrapper's
done-signal as an `i32` and no longer consults the job's streaming result at all. The cancel path
now reads the same check, so `Liveness::Unasked` plus a recorded exit settles a pending cancel
instead of deferring for ever.

**Why now** — `pmtui-codex` measured both halves against real private tmux servers (see
`docs/decisions.md`, "only the wrapper's exit is a completion, and both paths read the same one",
2026-12-22). The first is data loss: an inert claude that streamed a valid result and stayed alive
had its checkout DELETED when only the recorded socket pathname was made unavailable. The second is
a permanent stall: a cancel queued before the child started left the row `ready` with the marker
pending, because the result-wins check sat below the `Waiting` return.

**What was measured** — three mutations, each changing exactly one thing, each killing exactly one
named test: `|| job_result_of(row).is_some()` added back to the completion check kills
`a_result_streamed_without_a_wrapper_exit_does_not_retire_a_silent_row`; deleting the cancel arm
kills `a_cancel_is_settled_by_the_wrappers_exit_when_no_server_answers`; dropping that arm's
`if wrapper_finished` kills `a_cancel_defers_while_no_server_answers`. The `spawn_jobs` suite is 77
tests, all passing. Two existing tests changed premise rather than behaviour: the silence fixtures
carry a done-signal of `143`, so the two "defers on silence" tests now remove it to keep their names
true.

**Follow-ups** — `has_clients` still reads a failed list as `false`, which is the same
collapsed-silence shape in a cheaper guard; it is in `docs/review-backlog.md`. #206 is open and the
reviewer's hold is not yet lifted.
<!-- SECTION:FINAL_SUMMARY:END -->
