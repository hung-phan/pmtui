---
id: decision-207
title: >-
  2026-12-21 — the broker role is handed over, not alternated, so a pid guard
  cannot see it
date: '2027-01-02T10:57:53Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the `claimed_by`-pid guard is REJECTED for `retire_finished_jobs` (PR #200, closed
  unmerged). The cross-socket probe is fixed by recording the SOCKET, not by inferring from a pid.
- **Why the guard cannot work** — the broker lease is a `NonBlockingLockExclusive` flock
  (`lease.rs:158-170`) held for the dashboard's life, and the sweep runs only inside
  `is_spawn_broker()` (`refresh.rs:120`). Two live dashboards therefore never both broker; the role
  moves only when the holder's process EXITS and its fd closes. At that moment the pid in
  `claimed_by` is dead, so the guard returns false and the new broker judges the child on the wrong
  socket anyway — while the child is still running, because nothing kills a project terminal when
  its dashboard exits.
- **And it is not free, nor harmless** — a fork+exec per job row per 500 ms frame on the UI thread
  (~32/s at `MAX_LIVE_CHILDREN`), against the identical probe's existing use in the same file, which
  is rate-limited to 30 s and sits last behind two cheap short-circuits. It also breaks two things: a
  row skipped before `cancel_asked` never reaches `clear_cancel_marker`, so a cancel the parent asked
  for silently never happens; and `kill -0` reads a zombie as LIVE and `pid:0` as live always, each
  of which strands a row for ever.
- **Where the pid guard IS right** — `answer_orphan_receipts`, which iterates receipts under a
  SHARED project root, where another registry's live dashboard really is a concurrent writer. This
  sweep iterates one registry's own rows, which only that registry's single broker ever staged.
- **How this was gotten wrong** — the backlog row said the two dashboards "alternate the broker
  role". They cannot. I repeated the row rather than reading `lease.rs`, and told the human the fix
  was small on that basis. The row is rewritten.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

