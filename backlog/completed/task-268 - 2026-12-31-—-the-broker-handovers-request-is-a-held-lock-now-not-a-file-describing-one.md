---
id: TASK-268
title: >-
  2026-12-31 — the broker handover's request is a held lock now, not a file
  describing one
status: Done
assignee: []
created_date: '2027-01-02T11:05:29Z'
labels:
  - journal
dependencies: []
ordinal: 268000
workflow_history:
  - at: '2027-01-02T11:05:29Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-codex` then reviewed #296 and confirmed the thing I had flagged as "reasoned, not measured",
which is the category it has now caught me in four times: the CLI skipped the ENTIRE wait if its
join lost the race with a holder's own probe, and said it had waited. Exit 3 in 2ms against a real
drain on a `Ready` job, no request registered, the same 2ms and the same message when the waiters
path was a directory, and a 429ms exit-0 positive control for contrast. 5,254 of 100,000 real joins
answered `None` under continuous probing. Fixed: the join retries inside the same deadline, the
broker lock is re-tried each pass because it may have come free, and an I/O fault reports its own
cause instead of impersonating a wait. Two doc comments claiming "every caller is already retrying"
were the false premise and are corrected.

It also found one MORE flake of exactly the kind I had just fixed elsewhere: the dashboard test
asserted the external lock was free right after the guard dropped, and the `wait_until_free` above
it covers the BROKER inode, not the WAITERS inode. A controlled fork held that fd open. Now the
test asserts the dashboard's own field first and waits on the right inode before the external probe.

And it ran both mixed pairings against the exact base: old drain with new CLI and new drain with old
CLI both exit 3 with the row retained. Nothing corrupts, but a removal cannot cross the boundary, so
an upgrade needs the running holder restarted — documented.

My first attempt at testing the retry was WORTH NOTHING: a permanently held waiters file produces
the same refusal whether the loop retries or breaks, so a mutation replacing the retry with a
`break` left it green. The real test frees the file mid-attempt.

The follow-up I deliberately kept out of #295, landed on its own.

Every waiter for the spawn-broker lease now holds a SHARED `flock` on a per-registry
`.spawn-broker.waiters` file for exactly as long as it waits, and the holder probes with a
non-blocking EXCLUSIVE attempt, which fails precisely while any waiter lives. `lease::is_held` was
already that probe, so the new primitive is one function: `join_waiters`.

That answers, by construction, all three things the JSON marker could not. Two waiters no longer
overwrite each other's claim. A `SIGKILL`ed waiter leaves nothing, because the kernel releases its
lock rather than a cleanup step having to. And nothing reads `/proc`, so it works on macOS — the
regression I shipped earlier today and codex caught.

The work was not the probe, it was the DASHBOARD: `take_broker_role` asks once per frame, so a lock
taken and dropped inside one frame is invisible to a broker sampling between them. The guard lives
in `SpawnBroker::waiting` and is held across frames. The old marker API is deleted rather than left
as a second path.

One test lesson worth keeping: the overlapping-waiter assertion passed alone and FAILED under the
full suite, because a sibling test's fork inherits a just-dropped fd until it execs. That is exactly
what `wait_until_free` exists for, and its panic message already names the distinction — "a real
leak, not the fork window". I reached for the repository's remedy rather than a sleep.

→ `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".
<!-- SECTION:FINAL_SUMMARY:END -->
