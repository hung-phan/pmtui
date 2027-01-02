---
id: TASK-219
title: 2026-12-30 — the scheduler row test was reading one registry write too early
status: Done
assignee: []
created_date: '2027-01-02T11:04:38Z'
labels:
  - journal
dependencies: []
ordinal: 219000
workflow_history:
  - at: '2027-01-02T11:04:39Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `scheduler_server`'s checkout test waits for `has_checkout` (the branch on the
row) instead of `launched` (the socket). The panic also prints the row and the job log.

**Why** — CI failed `a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout`
TWICE in three runs on `main` (`6f2b88e` and `68d2276`), while the devbox passed 82 of 82. The first
failure said only `None`, because a bare `expect` threw away the reason `prepare_worktree` records.
With the log printed, the second failure named itself at once: `state: Attempted,
socket: Some("pm-sched-…"), branch: None` and AN EMPTY LOG. So no worktree had failed and nothing
had been refused — the socket is written by the staging pass and the branch by a later one, and the
test was racing one against the other. A loaded shared runner loses that race; a devbox wins it.

**Evidence** — the CI row dump above is the whole of it. The race cannot be demonstrated locally:
the group passes here either way, which is exactly why it reached `main` twice. The fix is justified
by CI's own evidence rather than by a local run, and a green CI run is the confirmation.
`cargo test --test integration scheduler_server -- --ignored` passes 3 of 3 here.

**Follow-ups** — none. The backlog row that asked for this diagnosis is deleted.
<!-- SECTION:FINAL_SUMMARY:END -->
