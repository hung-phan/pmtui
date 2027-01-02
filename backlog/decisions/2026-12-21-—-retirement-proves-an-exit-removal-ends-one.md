---
id: decision-211
title: 2026-12-21 — retirement proves an exit, removal ends one
date: '2027-01-02T10:57:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — two operations, not one. `session_ops::retire(reg_path, id)` takes NO driver, so it
  cannot kill: it drops the row and that session's state after the sweep has proven at the
  authoritative endpoint that the child exited and has written the answer itself. `remove` stays the
  human's, resolves the endpoint through the one row-then-receipt rule, and routes or stops BEFORE
  any kill, answer, prune or row drop. Both share `drop_row`, so the worktree, the dirty-work
  behaviour, the resume marker and the lease-held row drop cannot diverge.
- **Why** — the first attempt had the sweep retire through the human's path, which ends
  `session_name(id, root)` on whatever server the process is on. `pmtui-codex` measured both halves
  over two real servers: with a legacy row, NORMAL AUTOMATIC COMPLETION killed an unrelated pane of
  that name with no human involved and reported success; once a refusal was added, a finished row
  whose endpoint was recorded stayed ENABLED for ever while the status said "retired", because the
  already-final receipt stops any later attempt from completing it. One bug became the other because
  both paths were the same function.
- **`endpoint_of` is a FREE FUNCTION** — `remove` also runs inside `pmtui session --remove`, which
  has no `App` and no broker state. A second copy of the precedence rule there is a copy that drifts,
  and the first version of the refusal was exactly that: it read `Endpoint::of_row` alone and so
  missed the receipt evidence the harvest uses, which is the legacy case this work exists for.
- **SHIPPED AS A DOCUMENTED MIGRATION LIMITATION, on the reviewer's release call** — a new launch
  persists its endpoint BEFORE the launch, so this is a recovery exception for rows written by an
  older build, not an ongoing state. Designing a `--forget` verb and an abandonment receipt state is
  not a blocker for it. What the limitation costs, stated plainly: a parent may keep reading exit 3
  for ever, and retries cannot reconstruct evidence that was never recorded.
- **An unplaceable child is offered NO attach command, and told so where it is read** — a
  `NextAction` is machine-readable and its contract is that it is exact, so a guess is worse than an
  absence here: a session is named from the row's id and root alone, so a command naming the asking
  dashboard's own server does not fail politely for a child that is elsewhere — a same-named pane
  there makes it SUCCEED, in the wrong terminal. An earlier version printed ours and justified it as
  "a command a human can try". The receipt also says the child may still be running and its files
  are kept, because `outcome_unknown` with no explanation reads as "it is over", and a backlog row
  or a once-per-process log line is not where a parent looks.
- **An unplaceable launched row is REFUSED, and that leaves a dead end on purpose** — the row can
  then be cleared by nothing, because the harvest will not retire it either. The alternative was
  tried and is worse: dropping the row and sparing only the terminal, on the argument that an
  orphaned terminal is recoverable. REMOVAL IS NOT A ROW-ONLY OPERATION. `pmtui-codex` ran that
  version against real tmux with a live job in its own clean worktree, and it published `cancelled`
  naming the removing server, pruned the running child's checkout and purged its output while both
  panes survived. A row nobody can remove is recoverable; a deleted checkout is not. Forgetting a
  row safely needs a verb of its own and a receipt state meaning "abandoned, whereabouts unknown"
  rather than "stopped", which the contract does not have. → `docs/review-backlog.md`.
- **An unreadable registry is not an absent parent** — `parent_requests_dir` answered `None` for
  both, so a retirement could delete the only copy of a result on the grounds that nobody was
  waiting, having never looked anybody up. `parent_to_answer` returns the three-way answer.
- **A terminal receipt authorizes cleanup only when it is ABOUT this child** — `job_terminal_answer`
  took any terminal receipt at the path. The same `receipt_is_about` rule gates it now, because a
  request id is reused and this answer is what permits deletion.
- **A row with no launch at all is a person's own session** and proceeds normally. Only a row
  something was LAUNCHED for can have gone to another server.
- **An unreadable probe DEFERS** — `is_alive` returning `Err` now ends the cancel frame with nothing
  written and nothing sent. Reading it as "gone" answers a job that may be working; reading it as
  "alive" sends a signal and then a kill at a name nobody could confirm. Both were live shapes in
  this file within one day.
- **ANSWERING AND CLEARING ARE TWO STEPS, and only the first is once-only** — a third pass by the
  same reviewer found both ends of that. (1) The answer now GATES the retirement: when a parent
  exists and the receipt write fails, the row, its `job.log` and its worktree are kept, because they
  are the only copies of what the job did and retirement deletes all three. Measured by making a
  parent's requests directory unwritable for the length of one job: the receipt stayed `ready` and
  nothing was recoverable, because the row the retry needed was gone. (2) An answer that IS durable
  with a cleanup that failed — a contended write lease is enough — is RESUMED from the receipt on a
  later sweep, without rewriting it. Before, `job_already_answered` short-circuited the whole
  function, so the row stayed enabled for ever under a status line that had said "retired".
- **A cancel writes its receipt BEFORE it clears the marker** — the other order left a cancel
  neither recorded nor pending when the write failed, with the kill already done.
- **`retire` revalidates the LAUNCH, not the id** — an id is reused, a person can create a session
  at the id a retired job had, and retirement runs frames after the exit it acts on. The request id
  is checked when it is called and again inside the leased `retain`, so a row re-created under the
  same name while the cleanup ran is not dropped by mistake.
- **A status line reports what happened** — `retire_row` returns whether the row actually went, and
  the caller says "its row could not be cleared yet" when it did not. The answer is durable either
  way, and saying so is the difference between a recoverable state and a lie.
- **`Removed.row_kept`, because "kept" is not "removed"** — the keep-the-row behaviour above was
  added without telling the caller, which read every `Ok` as a removal: measured with a clean
  worktree LOCKED, the dashboard logged "retired · done" and then "finished clearing" about a row
  still on screen, having already discarded its drafts. The row's drafts now stay with the row.
- **The identity gate is the FIRST statement in `drop_row`, above the receipt too** — a receipt is a
  write, and a final one: a stale snapshot could publish `cancelled` for a session this process was
  no longer deciding about and only then refuse the cleanup. No test of the automatic path could
  catch that, because the automatic path writes no receipt — which is why the test now runs both
  arms.
- **Two of these tests passed for the WRONG REASON until they were mutated** — the ordering test,
  because its fixture row had no parent, so no receipt was written in either case; the `row_kept`
  test, because a worktree DIRECTORY in a non-repository reads as dirty, so the uncommitted-work
  branch returned one step before the code under test. Both use the reviewer's own setup now: a
  parented fixture, and a real worktree that is clean and `git worktree lock`ed. A test whose name
  states a behaviour, over code that does not run, is worse than no test.
- **Still open, deliberately** — `TmuxDriver::is_alive` maps EVERY non-zero exit to `Ok(false)`, so
  "no such session" and "cannot reach that server" are one answer at the `Driver` surface. The defer
  above is a caller-side mitigation, not the fix; the fix changes the `Driver` contract and belongs
  in its own change. → `docs/review-backlog.md`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

