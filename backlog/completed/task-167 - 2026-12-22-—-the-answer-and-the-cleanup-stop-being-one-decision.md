---
id: TASK-167
title: 2026-12-22 — the answer and the cleanup stop being one decision
status: Done
assignee: []
created_date: '2027-01-02T11:03:46Z'
labels:
  - journal
dependencies: []
ordinal: 167000
workflow_history:
  - at: '2027-01-02T11:03:47Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `finish_job_row` takes an `attested` flag and `stop_cancelled_job` gained
`CancelStep::FinishedUnseen`: an endpoint no server spoke about publishes the receipt and keeps the
row, the log and the worktree, and the frame that later gets a `Gone` finishes the cleanup. The
`has_clients` guard in the harvest is removed. `job_wrapper_finished` now uses the four-state
`read_done_signal` (`Absent` alone means "not finished"), and the cancel's `Err` joins the completion
arm.

**Why now** — three reviews in one round. `pmtui-codex` cleared the two cases it had measured before
and then measured a third: a real attached client, `remain-on-exit`, a wrapper exit of 0, and the
recorded socket made unreachable — published `Done`, removed the row and deleted the checkout under
the reader, against `docs/SPEC.md`. A review subagent independently found that an EMPTY done-signal,
which the wrapper publishes on purpose when it cannot read `$?`, now read as "still running" and
deferred such a row for ever; and that the harvest's `unwrap_or(Unasked)` and the cancel's `Waiting`
arm gave `Err` opposite meanings, so one path finished the case the other stalled on.

**What was measured** — six mutations this round, each changing exactly one thing, each killing
exactly one named test: forcing `attested` true in the harvest and in the cancel, dropping the
resume's `attested`, deleting the `Running` guard, narrowing the done-signal back to `Code(_)`, and
taking `Err` back out of the completion arm. The real-tmux ignored suite is 77 passed 0 failed, the
lib suite 1379, `spawn_jobs` 81.

**And the fixture that made three tests lie** — `fixture_with_records` wrote a done-signal of `143`,
which says "the wrapper exited, killed". Three tests about what happens when NOTHING is known were
testing a job that had recorded its own exit. The fixture now writes none, and the tests that need
one write it themselves.

**Follow-ups** — a second way to attest an ended server (the subagent's F6: without one, a job that
was the only thing on its server keeps a disabled row until a human presses `d`), and the done-signal
being writable by the job's own agent (its F4). Both are `docs/review-backlog.md` rows.
<!-- SECTION:FINAL_SUMMARY:END -->
