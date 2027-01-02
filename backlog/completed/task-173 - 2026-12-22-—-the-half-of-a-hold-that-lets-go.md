---
id: TASK-173
title: 2026-12-22 — the half of a hold that lets go
status: Done
assignee: []
created_date: '2027-01-02T11:03:52Z'
labels:
  - journal
dependencies: []
ordinal: 173000
workflow_history:
  - at: '2027-01-02T11:03:53Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — three tests and two comments, no behaviour. The spec's last two acceptance items:
`restoring_a_readable_receipt_lets_the_same_dashboard_finish_the_held_job` (`spawn_jobs.rs`) and
`a_receipt_with_a_future_next_action_offers_a_parent_no_command_to_run` (`spawn_cli.rs`), plus the
restore in the first one now restores the STAGED receipt rather than deleting the file, because
absence and a readable receipt take different arms of `job_terminal_answer`. The spec's status line
says built, and its acceptance list names the test covering each item.

**Why** — every hold in #209 was tested for holding and none for letting go. A hold that outlives its
cause is a stall nobody can clear, and the release is reachable only on the same actor, with no
restart.

**AND THE `disable_row` I ADDED COULD HAVE MADE THE HOLD PERMANENT.** The harvest selects rows by
`launch.kind` and `launch.state`; had it also filtered on `enabled` — which is exactly the kind of
filter a later change adds for tidiness — a held row would have left the sweep and never come back,
even once its receipt was readable. It does not filter on it, verified by adding
`.filter(|row| row.enabled)` as a mutation: my new test fails, and so does the pre-existing
`a_later_gone_finishes_the_cleanup_the_silent_frame_left`. The constraint is now a comment at the
filter naming the test, because nothing about that line says a hold depends on it.

**On the `next_action` item** — satisfied by the shape of the code rather than by anything added:
pmtui executes no `next_action` at all. It writes its own, and the one production reader PRINTS it as
`; next: <argv>`. An unknown `kind` fails the whole-receipt parse, so the command refuses with
`receipt_unreadable` and the parent is offered no argv. The test pins the printing, which is the half
a person could act on — a line offering a command is an invitation.

**Evidence** — `clippy --all-targets -D warnings`, 3170 tests, repo contract. Two mutations, each
killed: the harvest filtering on `enabled`, and (from the same run) the pre-existing cleanup test.

**Not run** — `coverage_test.sh` and the ignored real-tmux suite for this change alone; it adds tests
and comments and no production branch, and both were green on `d88eff3` an hour ago.

**Follow-ups** — a release. v0.4.8 is current and #209 is a data-loss fix every user of spawned jobs
wants.
<!-- SECTION:FINAL_SUMMARY:END -->
