---
id: TASK-262
title: 2026-12-31 — `p` on a paused far row stops pausing it again
status: Done
assignee: []
created_date: '2027-01-02T11:05:22Z'
labels:
  - journal
dependencies: []
ordinal: 262000
workflow_history:
  - at: '2027-01-02T11:05:23Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Settling a backlog row about a test's NAME found a real defect. `p_on_a_paused_remote_row_resumes_it_too`
asserted only that something reached the host, which a `--resume` mutation survived. Asserting WHICH
verb crossed showed `--pause` going over ssh to a row whose listing already said `enabled:false`:
the already-paused refusal reads the local registry, and a remote row is not in it.

`pause_session` now answers a paused REMOTE row above the remote arm, naming the key that lifts the
pause, and sends nothing. Remote only: gating on `!enabled` alone preempted `refuse_unstartable` and
cost an incomplete fork row and a staged spawn row their specific refusals, which two tests caught.

Mutations both ways: disabling the gate fails the remote refusal, widening it to local rows fails
the two local ones.

→ `docs/decisions.md`, "already paused is not a far write".
<!-- SECTION:FINAL_SUMMARY:END -->
