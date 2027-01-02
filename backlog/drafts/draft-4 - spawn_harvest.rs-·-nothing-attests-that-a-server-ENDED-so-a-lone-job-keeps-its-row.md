---
id: DRAFT-4
title: >-
  spawn_harvest.rs · nothing attests that a server ENDED, so a lone job keeps
  its row
status: To Do
assignee: []
created_date: '2027-01-02T11:06:04Z'
labels:
  - review-finding
dependencies: []
ordinal: 303000
workflow_history:
  - at: '2027-01-02T11:06:05Z'
    status: To Do
  - at: '2027-01-02T11:37:23Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "observed, not yet diagnosed".

**`spawn_harvest.rs`** · `nothing attests that a server ENDED, so a lone job keeps its row`
  - **Claim** — the prune now waits for a `Liveness::Gone`, and a job that was the only session on
    its server never gets one: that server exited with its last pane, so every later frame reads
    `Unasked`. The parent is answered, but the row stays listed and disabled with its worktree,
    branch and state dir, under a status line about a terminal nothing will ever confirm. Raised by
    a review subagent (F6) against the fix itself.
  - **Why it survives** — in ordinary use the agent server hosts the user's other terminals and
    answers `Gone` on the next frame, so the strand needs a server that had nothing else on it; and
    `d` still clears it, with full authority, because a human asked. The alternative is the measured
    data loss. `pmtui-codex` showed a second read of the same unreachable socket cannot separate
    "that server ended" from "that socket moved", so the second route is not a second probe.
  - **RECLASSIFIED (2026-12-23) as a diagnosed retention limitation, not an undiagnosed defect**, by
    `pmtui-codex` reading the current tree. Three corrections to this row's own text:
    - `Liveness::Gone` IS OBSOLETE. The prune gates on `Attested::may_prune`, which is only
      `ThisLaunchIsGone` (`app/spawning.rs:217`), reached through `verdict.may_prune()`
      (`app/spawn_harvest.rs:186,189`). Read those, not a type that no longer exists.
    - THIS ROW'S SECOND SUGGESTED FIX IS REFUTED. The orphan sweep takes `Ready` receipts ONLY and
      excludes rows still listed (`app/spawn_harvest.rs:219-230`), so it cannot reach a listed row,
      and a FINAL receipt supplies no death evidence in any case — that is the two-authorities rule,
      not an accident of the sweep.
    - `d` DOES NOT CLEAR IT EITHER, which this row implied it did: a silent identity-bearing launch
      is refused (`session_ops.rs:1023-1042`), and `--launched-on` supplies only a missing ADDRESS,
      never a missing server ANSWER (`:974`).
  - **NARROWED (2026-12-30) by the scheduler's own server.** A SCHEDULED job no longer reaches this
    strand: `scheduler::job_socket` gives those jobs a server of their own and `keep_server_answering`
    sets `exit-empty off` on it BEFORE the launch, precisely so the server outlives its last pane and
    can still answer. → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and
    the done signal is not evidence". What is left is an agent's CHILD job on a server holding
    nothing else, which in ordinary use is not the agent server — it hosts the human's terminals.
  - **Fix** — independent evidence that a server ENDED, which is not a reread of its socket; or an
    explicitly CHOSEN retention policy for a row nothing can place. Keep the two authorities. NOT
    `exit-empty off` on the agent server: that is server-wide, so it would silently change the
    lifetime of a server a human attaches panes to, which is the reason the scheduled jobs got a
    server of their own instead.
    → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
<!-- SECTION:DESCRIPTION:END -->
