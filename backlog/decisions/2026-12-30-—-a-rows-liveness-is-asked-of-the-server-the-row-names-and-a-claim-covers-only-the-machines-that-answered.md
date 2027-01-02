---
id: decision-284
title: >-
  2026-12-30 — a row's liveness is asked of the server the row names, and a
  claim covers only the machines that answered
date: '2027-01-02T10:59:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** three fixes to what the scheduler tab and its CLI SAY, all from one laptop test pass on
`main` `3084109`.

1. `refresh` resolves a per-row driver through the new free `scheduled_job_socket`, so a scheduled
   job's liveness, attachment and activity are read from the server pmtui owns for jobs rather than
   from the agent server. `scheduled_job_server` now calls the same helper, so `d`, Enter and the
   refresh share ONE definition of the row class.
2. `pmtui schedule` appends `(no pmd runs here, so nothing fires it)` to `detail` when a committed
   write leaves ITS OWN task on and no pmd holds the lease — so the plain text carries the fact that
   `--json`'s `pmd_ready: false` already carried.
3. The scheduler tab's empty line counts only the machines that answered, while the pane TITLE keeps
   naming the whole fleet.

**Evidence:** a far host ran four scheduled-task items from a laptop and found all three.

- A job in `sleep 300` drew `offline` under a header reading `0 running · 1 idle` for ~37 seconds,
  while the `d` confirmation on the same frame said "The agent is still live". Read in code:
  `refresh.rs` asked `TmuxDriver::with_socket(&self.socket)` about every local row, and
  `scheduler::job_socket` is a different server, where `is_alive` exits non-zero and parses as a
  calm `Ok(false)`. `a_running_scheduled_job_reads_live_rather_than_offline` fails `ready` without
  the per-row driver.
- `--create` with no pmd printed `sched-np: scheduled daily at 23:59` and exited 0; the far host
  lost a test run to it. `render` prints `detail` alone without `--json`.
- With an unreachable host the tab read `no scheduled tasks on this machine and deadhost` one line
  above `deadhost could not be reached (unreachable) — its tasks are unknown`. The mutation check
  prints that exact frame.

**Alternative rejected:** making the note in (2) depend on `any_enabled` rather than on the task the
verb wrote — it appended "nothing fires it" to a DELETE, which reads as a failure of the removal.
`a_delete_that_matches_what_was_seen_removes_the_task` caught it. Also rejected: narrowing the pane
title in (3) to the answered machines, because a title says what the list COVERS and the sentence
below it is a CLAIM about what is there; the two are different statements and the hosts with no
answer already each have a note.

**Consequence:** the Remove confirmation's "The agent is still live" is STILL unconditional — it is
drawn from `Confirmable` and an id, with no view, so it says that about an offline row too. That is
pre-existing and not the scheduler's, and it is in `docs/review-backlog.md` rather than fixed here.
A fourth surface asking which server owns a row must call `scheduled_job_socket`, never re-derive
`scheduler::job_socket`: the row's `launch.socket` is attested with the attempt, and a row staged
before that field existed names the agent server.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

