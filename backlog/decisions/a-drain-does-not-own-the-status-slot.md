---
id: decision-340
title: a drain does not own the status slot
date: '2027-01-02T11:00:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01. The product question was answered first and the test change waited for a number; the
number turned out to be derivable, so no flake had to be caught to get it.

**The flake.** `a_drain_keeps_running_until_the_request_it_found_is_answered` asserted
`status.starts_with("draining: ")` at a fixed twelfth frame. On macOS it found "dashboard spawned
service-2 from service" instead, in 2 of 3 runs of a branch and 1 of 2 of unmodified `main`; never on
this devbox. Whether the launch completes inside those twelve frames is real process timing, and
that is the whole race.

**BOTH STATUSES ARE TRUE AND THE NEWEST WINS, which is correct.** `broker_loop` writes
`draining: {why}` only inside the refresh block and `step_spawns` writes `dashboard spawned …`
between refreshes. A launch completing is newer news than "still draining", and suppressing it to
keep `draining:` on screen would hide what actually happened. So the product is right and the
assertion was wrong: the drain's guarantee is that it keeps running while it owes, and that a LATER
refresh puts the reason back where a person looking for their unrun task will find it.

**The number came from the constants, not from a flake.** A refresh lands when the clock has
advanced `REFRESH_MS` (500) and a frame advances it by `READINESS_GAP_MS` (100), so a run of six
frames ends ON a refresh — which makes the refresh the last thing to write the status. The backlog
row had said to write the assertion where it could be run or to run the full suite on macOS first,
on the grounds that a timing assertion written blind is how two fixes shipped wrong the same day.
Reading the cadence off the two constants is neither blind nor macOS-only.

**AND THE macOS STATE IS NOW WRITTEN DIRECTLY**, so the recovery is tested on every platform instead
of only where the launch happens to win the slot. The test puts the exact line those runs showed
into `app.status` and then asserts a refresh replaces it.

**A trap worth naming, because it cost a wrong diagnosis here first.** Each
`run_frames_draining` call starts a FRESH run with its own clock at zero, so a run shorter than one
refresh period reaches no refresh at all. Stepping two frames at a time never rewrote the status,
which read as the product failing to recover when it was the harness never letting it try.

**Verified by removing the write**, not by the test passing: with `app.status = format!("draining:
{why}")` deleted, the test fails on the reason never reaching a person — the half the backlog row
said must not be dropped, because `Stopped::Asked` alone passes without it.

**The Mac session also ran the flake hunt to its end: 0 failures in 10 full suite runs** on current
`main` plus the #309 fixes, logs kept. So this lands as a correctness fix to an assertion that
asked for something the product never promised, not as a regression gate.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

