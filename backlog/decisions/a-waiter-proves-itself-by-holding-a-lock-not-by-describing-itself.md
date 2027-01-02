---
id: decision-329
title: a waiter proves itself by holding a lock, not by describing itself
date: '2027-01-02T11:00:28Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31, replacing the yield MARKER introduced the same day by "a refusal that says stop a
process must have tried asking it first". The handover it added was right; the marker it used to
carry the request could not answer the holder's only question.

**The question is "is anybody waiting right now?"** A JSON file naming a pid and a time cannot
answer it, and `pmtui-codex` measured all three ways it fails on real processes:

- ONE MARKER PER REGISTRY, so two waiters overwrite each other's. A published and paused; B
  overwrote it, timed out normally and CLEARED it; A was still alive and waiting, spent a further
  3805ms retrying and returned 3 with a willing drain still holding the lease. No instruction-level
  race needed. The read-then-unlink cleanup could also remove a DIFFERENT writer's fresh marker.
- `SIGKILL` SKIPS THE CLEANUP, so a killed waiter's marker lingered to the 60s age bound and both a
  resumed holder and a fresh drain handed over to nobody.
- A `/proc` CHECK ON THE PID, tried in between, REGRESSED: the asker had already exited before the
  broker sampled, so handover stopped happening, and on a host with no `/proc` it stopped existing
  at all. → "the asker waits, rather than the holder guessing who asked".

**Chosen.** The LOCK IS THE REQUEST. Every waiter holds a SHARED `flock` on a per-registry
`<registry>.spawn-broker.waiters` file for exactly as long as it waits; the holder probes with a
non-blocking EXCLUSIVE attempt, which fails precisely while at least one waiter lives. Overlapping
waiters each hold their own, and the kernel releases a dead one's — so both failure modes are
answered by construction rather than by a cleanup step that a kill can skip. `lease::is_held` was
already exactly that probe.

**The primitive is measured, not assumed.** `pmtui-codex` ran it on this Linux host: a
`LOCK_EX|LOCK_NB` probe acquired with no waiters, BLOCKED with two independent shared holders,
STAYED blocked after the first exited normally, and acquired once the second was `SIGKILL`ed and
reaped. The ordinary-exit step is the one that distinguishes "the lock tracks live holders" from
"the lock tracks the file".

**What the work actually was.** Not the probe — the DASHBOARD. `take_broker_role` asks once per
frame, so a lock taken and dropped inside one frame is invisible to a broker sampling between them.
The guard therefore lives in `SpawnBroker::waiting` and is held across frames, released when the
dashboard becomes the broker or stops wanting to. A headless broker that loses the race still joins
nothing, or two drains would stand aside for each other for ever.

**A CONTENDED JOIN IS PART OF THE WAIT.** The first version gave up when `join_waiters` answered
`Ok(None)` — the microseconds a holder's own `is_held` test holds the file — and then reported that
the holder "had not done so within the wait", having neither waited nor registered. `pmtui-codex`
measured exit 3 in 2ms against a real drain on a `Ready` job, 5,254 of 100,000 real joins answering
`None` under continuous probing, and the identical 2ms message when the waiters path was a
DIRECTORY, which is an I/O fault wearing the same words. So the join retries inside the same
deadline, the broker lock is re-tried each pass because it may simply have come free, and an I/O
error reports its own cause. Two `lease.rs`/`drain.rs` doc comments claimed "every caller is already
retrying"; that was the false premise and it is corrected.

**Consequence.** Nothing is deleted any more: the FILE is permanent and only the lock on it is
transient, so there is no read-then-unlink pair to clobber a concurrent claim. An ERROR from the
probe must not read as "somebody is waiting" — keeping the lease is the conservative answer, and a
probe that cannot run proves nothing. A `None` from the shared acquire means the holder's own
exclusive test lock held the file for the microseconds that attempt landed in; every caller is
already retrying.

**UPGRADING A RUNNING FLEET NEEDS A RESTART, because there is no dual protocol.** `pmtui-codex`
ran both mixed pairings against the exact base (`80b77ed` vs this change): an OLD drain with a NEW
CLI, and a NEW drain with an OLD CLI, both exited 3 after 3908ms with the row retained. Neither
corrupts anything — the old side simply never sees the new side's request — but a removal cannot
succeed across the boundary. So an already-running drain or dashboard holding a long-running job
must be restarted after an upgrade, which is the same advice as "a process that predates its file
should say so" gives for a schema change, and for the same reason: a role holder keeps its code for
its process life.

**Testing note worth keeping.** The overlapping-waiter assertion passed alone and FAILED under the
full suite: a sibling test's fork inherits a just-dropped fd until it execs, so the lock reads as
held for that window. `wait_until_free` (`src/bin/pmtui/tests/mod.rs`) is this repository's
existing remedy and its panic message names exactly this distinction: "a real leak, not the fork
window".

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

