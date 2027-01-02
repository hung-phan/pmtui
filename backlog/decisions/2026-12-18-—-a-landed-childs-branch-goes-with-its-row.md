---
id: decision-184
title: 2026-12-18 — a landed child's branch goes with its row
date: '2027-01-02T10:57:25Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — removing a job's row (retirement or `d`) deletes its `pm/*` branch after the
  worktree is pruned, with `git branch -d`: git deletes it only when its commits are on the
  checkout's HEAD. An unlanded branch, one whose worktree was kept dirty, and any branch while the
  checkout is on a detached HEAD (where `-d` checks the bare commit, which the next checkout
  orphans) stay. Work applied with `a` is copied by cherry-pick, so its branch stays too.
  `worktree::drop_branch` changed from `-D` to `-d`; it had no production caller.
- **Why** — since children land their own commits, every run left a `pm/*` branch holding nothing
  the checkout lacked: a scratch repo had three after three children. The old rule ("a commit's
  last home is not ours to drop") still holds, and `-d` is how it is kept: a branch that is not the
  last home is the only one that goes.
- **Rejected** — `-D` after our own ancestor check (two checks where git's one suffices); deleting
  at harvest time instead of removal (the row's worktree must go first, since git refuses to delete
  a branch checked out in a worktree).
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

