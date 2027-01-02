---
id: decision-290
title: 2026-12-30 — a delegated write runs off the render thread, under a key
date: '2027-01-02T10:59:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** the Scheduler tab's delegated writes DISPATCH and answer separately.
`App::dispatch_schedule` inserts a `WriteSlot` under a `WriteKey` of
`(ssh target, registry, kind, id)`, hands the ssh run to `App::spawn_write`, and returns a TAG.
`App::drain_sent_schedules` collects every answered slot once per frame, sets the status from the far
host's own words, asks that host to list again whichever way it answered, moves the cursor to the
spot recorded with the dispatch, and closes the form ONLY when its `sent` tag matches. The other five
delegated call sites in `remote_ops.rs` still run inline and are unchanged.

**Evidence:** a far host measured the cost of running them inline — with ssh stalled 40 s by a
wrapper, `Esc` took effect 40.2 s after `Enter`. A deadline is not the answer, which
`run_delegated_read`'s own doc already said and that host reached independently: a timeout does not
undo the far write, and calling one "could not reach" invites the duplicate. So the KEYS stop
waiting and the write runs to its own end.

**Alternative rejected:** a cosmetic in-flight marker. I claimed the surface's idempotency made the
gate unnecessary and `pmtui-codex` refuted it by call site — `session --message` types TWO turns on a
duplicate, session create and `--fork` each reserve a fresh id, and a repeated `--restart` can stop
the REPLACEMENT. The freeze was doing real work as a gate, so one operation per key is a correctness
device and not decoration. Also rejected: keying per HOST, because an unbounded stall on one row
would then block every write to every other row on that machine.

**Consequence:** a second submit for the same key is REFUSED, not queued, because the far lease orders
ARRIVALS and not keypresses — two writes from one read can commit the first intent and refuse the
second as stale, and an old enable can arrive after a new disable and turn a task back on. `Esc`
dismisses the form and never the write: nothing here can recall a change already on its way.

THE TWO WAYS SSH FAILS ARE NOT ONE FACT, and a first refactor collapsed them until a test caught it:
ssh that could not START sent nothing, so nothing landed; a link that DIED after dispatch may well
have landed, which is why `WriteDone::Unknown` carries its whole sentence rather than having one
composed for it.

**How it is tested without a thread:** `SpawnWrite` is the one seam between "this blocks on ssh" and
"this happens now". Production hands the job to a thread; a test runs it INLINE, so a dispatch and
its answer are one step, and a second test HOLDS the job to see what the dashboard does while a write
is still out. This repo has lost CI runs to timing-dependent locks three times; a seam is cheaper than
a fourth. `tests/schedule.rs`'s `press` now also runs the frame's collect step, which is what the
real loop does.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

