---
id: decision-242
title: 2026-12-23 — the files a row names are deleted under its lease
date: '2027-01-02T10:58:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`retire` revalidated the launch and the leased `retain` checked it again, but the worktree prune and
the state purge ran BETWEEN those two reads and outside the lease. Every deletion is addressed by
`(root, id)` alone, so all of them belonged to whichever launch held that id at the moment they ran:
a session re-created at the same id and root inside that window had its files cleared.

**Induced, not traced.** The row had only ever been a code trace.
`a_cleanup_cannot_clear_a_session_re_created_while_it_ran` makes the LEASE ITSELF the rendezvous: the
re-creation takes the registry write lease first, the retirement runs on a thread, and the
re-creation writes the new `request_id` and releases in one `WriteLease::update`. With the fix the
retirement is parked on the lease for that whole window and cannot act at all — no timing assumption
anywhere. Without it, the recheck and the entire purge need no lease and run inside the window.
Removing the fix fails it with "the re-created session's state is left alone": the purge had run on
the re-created session's subtree, and the retirement still returned `Ok`.

**Chosen.** `Registry::lease(path) -> WriteLease` hands back the HELD lease and `WriteLease::update`
performs the one `load → f → save` under it. `Registry::try_update` is now `lease(path)?.update(f)`,
so there is still exactly ONE read-modify-write in the codebase and no hand-rolled
load → mutate → save. `drop_row` takes the lease BEFORE `still_the_same_launch` and writes `retain`
through it.

**The claimed blocker was not one.** The row said the lock "cannot be held across" the fs work because
`Registry::update` takes the same lock. It could — nobody had split acquisition from the
read-modify-write. A second `flock` on a second fd would indeed have answered `WOULDBLOCK`.

**Lock ordering: unchanged, because no lock was added.** One lock, acquired in one place
(`src/registry.rs`). A nested `try_update` inside a leased scope cannot hang either: `flock` is per
open file description and the probe never blocks, so it reports `Contended` after its budget.

**The dirty-worktree guarantee is untouched**: the prune still decides `state_kept`, and
`state_kept && !asked_by_a_person` still returns early KEEPING the row. Only the extent of the hold
changed.

**A second loss closed with it.** A contended registry used to purge the state, prune the worktree and
publish a `cancelled` receipt and THEN answer `Retryable`, inviting the caller to repeat it. It now
refuses before touching anything.

**Known cost.** A removal holds the registry write lease across `git worktree remove`, so a
concurrent registry write can wait up to the 100 x 20ms budget and then get the retryable
`Contended`. Not measured on a large repository.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

