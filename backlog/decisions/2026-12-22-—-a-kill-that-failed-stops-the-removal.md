---
id: decision-222
title: 2026-12-22 — a kill that failed stops the removal
date: '2027-01-02T10:58:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `session_ops::remove` refuses when `driver.terminate` returns `Err`, before `drop_row`
runs. The refusal is `Terminal`, leads with the id, and says nothing was deleted and the parent was
not told it was cancelled.

**Evidence.** The line was `let _ = driver.terminate(session);`, which discarded a genuine failure —
a denied kill, tmux not on `PATH`, `lost server` — exactly like an already-gone session. `drop_row`
then ran in full: a final `cancelled` receipt to the parent, the resume marker deleted, the chat lock
cleared, `git worktree remove` plus the branch, `purge_session_state`'s `remove_dir_all` of the whole
session subtree, and the registry row dropped. Exit 0, "removed", with the agent still running.

Demonstrated by mutation rather than argued: reverting the guard makes
`remove_refuses_when_the_terminal_cannot_be_stopped` fail with
`Removed { warnings: [], state_kept: false, row_kept: false }` — the row dropped while the kill
failed. A second mutation, `Retryable` in place of `Terminal`, fails the `is_retryable` assertion.

**Idempotence is not at risk.** `session_already_gone` keeps every "there is nothing there" wording on
the `Ok` side — `no server running`, `can't find session`, `no sessions`, `error connecting to` — so a
restart on a host whose tmux is not up still succeeds, which is the regression that predicate exists
to prevent. Only a real failure reaches the refusal.

**Alternative rejected.** Separate `terminate`'s collapsed outcomes — "the kill ran" against "nothing
was there to ask" — which is what `docs/review-backlog.md`'s "a kill that never reached a server
reports success" proposes. An independent audit, briefed without a conclusion, found that it does
not fix the measured wrong result and that two problems sit in front of it. First, the ignored `Err`
above, which needs no new API. Second, `kill-session`'s stderr carries NO server identity, so even a
perfectly reported outcome is `Liveness`-grade, never `ServerAnswer`-grade — and `Liveness` is
already documented as superseded for every destructive decision with no production caller left. A new
outcome built on stderr matching would also inherit the fragility `liveness` was fixed to abandon:
reading `can't find session` as proof of absence is wrong on the same tmux version, because a live
but EMPTY server answers differently. The backlog row stays open and now records why its own fix is
second, not first.

**Consequence a later change must respect.** With tmux broken, a row is temporarily unremovable. That
is the same dead end → "a refusal names every loss it prevents, and leads with the id" already
accepts for an unplaceable row, and it is the conservative failure: a row nobody can remove is
recoverable, a deleted checkout is not. Also note what the audit established about coverage — all
eight test drivers answer `terminate` with `Ok` unconditionally, so a future change that wants to act
on a *distinction between* already-gone cases cannot be tested through the existing fakes at all.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

