---
id: TASK-116
title: 2026-12-18 — the two conductor-integration gaps are filed where they belong
status: Done
assignee: []
created_date: '2027-01-02T11:02:54Z'
labels:
  - journal
dependencies: []
ordinal: 116000
workflow_history:
  - at: '2027-01-02T11:02:55Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md` gains a "confirmed by dogfooding, unfixed (2026-12-18,
conductor integration)" section with two rows; RETIRES the orphan-receipt row, which #146 fixed; and
files one row handed over by the laptop session, that two dashboards on one registry with different
sockets probe each other's jobs on the wrong socket: a remote dashboard cannot see a far host's child jobs,
and a host with pmd but no dashboard dispatches a child into a void. Each carries its trace, its fix
shape, and what is ruled out.

**Why** — both were found by running a real conductor against this repo, and both were recorded only
as a Follow-ups line in the #143 entry below. That is the wrong file: `docs/review-backlog.md` owns a
finding a review confirmed and nobody has fixed. An independent review had already caught exactly
this misfiling in the 2026-12-17 work, and it was repeated a day later with findings of my own, so
the correction is recorded rather than quietly made.

**Evidence** — the second gap is measured: two spawn requests sat unclaimed with
`spawn --status` answering `children: []` until a dashboard was started on this host, because an
unclaimed request has no receipt. The laptop session traced the same path independently and reached
the same cause. The first gap is read straight off `src/remote/host.rs`, `message_cli.rs` and
`src/remote/view.rs`, whose own comment states the consequence.

**Follow-ups** — the remote-visibility row's SEEING half was fixed by #147 (`5e7a512`) while this
branch was open, so the row now carries only the integration half: a far child is visible but its
commit cannot be applied. The pmd-broker row is mine to take next, now that the laptop session's
orphan-receipt branch has landed as ceb9f0c (#146): its fix touches `app/spawning.rs`, the same state machine, and that file's write
ordering is one `docs/decisions.md` forbids reordering. The remote-visibility row is unassigned, as is the two-dashboard row.

**Correction to the handed-over finding** — the laptop session named the retirement path. Reading both
probe sites here showed the CANCEL path is worse: `stop_cancelled_job` treats an absent session as
"already gone" and writes the `cancelled` receipt for a job still running on the other socket, and a
job is answered once, so the result it later writes is discarded. That distinction is in the row.
<!-- SECTION:FINAL_SUMMARY:END -->
