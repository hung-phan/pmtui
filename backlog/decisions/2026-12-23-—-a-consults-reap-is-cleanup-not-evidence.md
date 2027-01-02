---
id: decision-238
title: 2026-12-23 — a consult's reap is cleanup, not evidence
date: '2027-01-02T10:58:31Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`docs/review-backlog.md` carried "five decider reaps still act on `Err` alone" and prescribed
guarding four `supervisor.rs` `terminate` calls against `Killed::Unconfirmed`. The reads were right;
**the prescription was wrong**, and acting on it would have been a regression.

**Why none of the four is guarded.** Each already holds its own evidence and terminates as cleanup
AFTER it: a passed deadline, an `Orphaned` observation, an unreadable done-signal, or an exit code
read from the signal. So `Unconfirmed` cannot make a recorded outcome false — unlike `remove`,
`abort`, `fork_core.rs:523` and `daemon/reap.rs`, where the kill ITSELF was the claim. A genuine
`Err` still gates all four, and a replacement NAMESAKE can still be killed by any of them: `Killed`
rules out silence, never substitution.

**Nor is `Unconfirmed` exempt from the streak, which is what I tried next.** I proposed carving it
out of `advice_failed` the way the frozen branch carves out an attach, reasoning that an unreachable
socket would latch the decider off in three consults. `pmtui-codex` refuted it on two counts.
`advice_failed` is this session's consult-DELIVERY circuit breaker and a transport fault is exactly
what it exists to count; and a kill can also fail after a genuine no-result or after a successful
exit, which nothing at these sites can tell apart, so the exemption would suppress real failures.
The premise was wrong too: `ensure_session` runs before `advise_step` and treats an unreachable
worker as absent, so a continuously lost socket does not need three timeouts to latch — a failure to
spawn latches immediately.

**What the review found instead: three strings that were false.** Each was measured in a scratch copy
of the scheduler, not read.

- **"no answer within {N}s" is about COLLECTION, not production.** The deadline check runs BEFORE
  `observe`. A valid nonce-bearing verdict with exit 0, written before the clock passed the
  deadline, still recorded this and still counted streak 1. Now reads "no answer **collected**
  within {N}s".
- **The frozen branch overstated the attachment.** `frozen` records that a freeze was granted ONCE,
  not that a human held the pane for the allowance. An attach at +10 and a detach at +11, left to
  expire, told that human they had been attached for longer than 210s. Now reads "the deadline was
  extended once for an attached human and still expired after {N}s", and the reason is independent
  of whether the kill was confirmed.
- **`Orphaned` does not mean the session died.** It also covers a present-but-unparseable
  done-signal on a perfectly live session (`tmux/driver.rs`). "the consult session died without
  recording an exit code" is a claim this arm cannot make; it now reads "the consult recorded no
  usable exit code".

**What landed.** `reap_consult` centralises the four calls, keeps `Unconfirmed` NONBLOCKING, and
emits one terse `pmd.log` line naming the session and tmux's own detail — the only breadcrumb for a
leaked `pmsup-*` pane, since the consult's shell `timeout` and the `OWNED_PREFIXES` sweep bound that
leak on a REACHABLE socket and promise nothing about an unreachable one. The line deliberately does
NOT describe what the tick recorded: logging precedes persistence, and a dialog input-lock retry can
re-park and log the same session again. `an_unconfirmed_reap_does_not_change_what_a_timed_out_consult_records`
pins the contract; mutating `reap_consult` to refuse on `Unconfirmed` — the backlog's prescribed fix
— fails it.

**Consequence.** Do not widen the `Killed` guard to these sites by analogy with the guarded ones. The
test is there to make that patch fail rather than merely look wrong.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

