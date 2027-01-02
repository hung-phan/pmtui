---
id: TASK-157
title: >-
  2026-12-21 — a backlog row described a mechanism the lease forbids, and I
  built on it
status: Done
assignee: []
created_date: '2027-01-02T11:03:36Z'
labels:
  - journal
dependencies: []
ordinal: 157000
workflow_history:
  - at: '2027-01-02T11:03:37Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md` only. The row "two dashboards on ONE registry with
different sockets probe each other's jobs on the wrong socket" is rewritten around the mechanism
that actually exists, the fix the premise calls for, and the fix that was measured and closed.

**Why** — I read the row, called the fix "small" to the human on its strength, built it, and a
review showed the row's model is wrong. The broker lease is a `NonBlockingLockExclusive` flock held
for the dashboard's life, and `retire_finished_jobs` runs only inside `is_spawn_broker()`, so two
LIVE dashboards never both broker and never alternate. `lease.rs:128-131` says as much in so many
words — the dashboard singleton is per `(registry, socket)` so both dashboards run, and only the
lease holder brokers. The real sequence is a HANDOVER: A brokers, launches a child on its socket, A
exits, its flock releases, B takes the lease, and B asks its own socket about a child that is still
running on A's — because nothing kills a project terminal when its dashboard exits.

**What that cost** — PR #200, closed unmerged. Its `claimed_by`-pid guard cannot fire at a handover,
because the role moves only when the holder dies and that pid is then dead. It also added a
fork+exec per job row per 500 ms frame on the UI thread, and it broke two things: a row skipped
before `cancel_asked` never reaches `clear_cancel_marker`, so a cancel the parent asked for silently
never happens, and `kill -0` reads a zombie as live and `pid:0` as live always. Nothing from it
reached main.

**Evidence** — the premise measured with two real tmux servers: `has-session` for a session another
socket owns exits non-zero whether or not that socket has a server, and `TmuxDriver::is_alive` is
`Ok(status.success())`, so both become "not alive" with no `Err` to catch. The lease, the gate and
the singleton read from `lease.rs`, `refresh.rs:120` and `spawning.rs` rather than inferred.

**Follow-ups** — the fix is the SOCKET: `state::SessionInfo` already defines a `socket` field that
nothing writes, and `ReceiptSession` carries `tmux_session` with no socket beside it. That is a wire
change to the receipt, so it is the human's to approve before I make it.
<!-- SECTION:FINAL_SUMMARY:END -->
