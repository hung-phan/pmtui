---
id: decision-234
title: 2026-12-23 — silence is not an orphan
date: '2027-01-02T10:58:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `tmux::observe` replaces its `is_alive` call with `observe_server`, compares the
answering server against the identity the launch recorded in `StepHandle.server`, and reports a new
`Observation::CannotObserveYet` when nothing trustworthy answered. `supervisor.rs:658` takes that
variant in the SAME arm as `Running`: re-park, consume nothing, move no deadline, count no failure.

**Evidence.** `pmtui-codex`, 2026-12-23. `TmuxDriver::is_alive` runs `tmux has-session` and returns
`Ok(status.success())` (`real.rs:775`), so an unreachable socket answers `Ok(false)` exactly as a
session that really ended does — and `observe` called both `Orphaned`. For a decider consult that
abandoned the run BEFORE its deadline, escalated a question that was still valid, and incremented
`no_result_streak`; three of those latch the decider off.

**ONLY A MATCHING NONEMPTY IDENTITY MAY SPEAK FOR THIS LAUNCH**, which is why this is not simply
"retry on `Unasked`": a replacement server listing the session absent is definitive only about
ITSELF. A mismatch, a missing identity on either side (`None`/`None` included), a server that did not
answer, and a probe that could not run all mean "ask again". Presence is treated the same way in both
directions — an unverified server reporting the session PRESENT does not make it `Running` either.

**A swap, not a second probe.** Keeping `is_alive` and adding `observe_server` would be a second
observation of the same socket, able to overturn the first — the shape `pmtui-codex` objected to when
the redundant liveness call was removed from the harvest. `observe_server` answers presence and
identity in ONE connection, and `handle.server` is what the launch's own `new-session` reported.

**The done-signal still outranks everything.** The first read short-circuits and the second happens
before either `Orphaned` or `CannotObserveYet` is returned, so a wrapper exit landing DURING the tmux
call wins immediately. A done-FILE I/O fault still propagates as `Err`, kept distinct from a probe
error, because the caller reports an unreadable signal rather than retrying.

Three mutations, each caught by a named test: dropping the identity comparison and collapsing
`CannotObserveYet` into `Orphaned` each fail `a_replacement_server_saying_absent_is_not_an_orphan`
and `an_unverifiable_identity_is_not_an_orphan`; skipping the second done-signal read fails
`an_exit_written_during_a_replacement_observation_still_completes` and the pre-existing
`observe_wins_race_when_signal_written_during_liveness_check`.

**A FIXTURE THAT DOES NOT LOOK LIKE A LAUNCH HIDES THE BEHAVIOUR UNDER TEST.** Four existing tests
flipped to `CannotObserveYet` because the shared `handle()` helper recorded `server: None`, which is
unverifiable by the new rule. The fix was to make the FIXTURE faithful — `FakeDriver::spawn_step`
records `FAKE_SERVER` — not to weaken the guard to accept an unverified server, which would have
undone the change while leaving every test green. `pmtui-codex` independently confirmed that call and
ran all 13 driver tests.

**Consequence a later change must respect, and the "expiry still escalates" promise is NARROWER than
I first wrote it.** This does NOT bind the deadline's own name-based kill to a server; that remains
the separate identity-binding work. `pmtui-codex`, qualifying the claim: `supervisor.rs:615` restores
`inflight` and returns `Err` when `terminate` itself errors, so persistent GENUINE termination errors
can still prevent the normal timeout escalation — an `Ok(Unconfirmed)` cannot. A replacement NAMESAKE
can also be targeted at expiry by that same unverified `terminate`. Both predate this change, and the
observation fix does not establish safe reaping: it only stops an unreachable socket being read as an
exit. Never make a successful reap a precondition for escalation.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

