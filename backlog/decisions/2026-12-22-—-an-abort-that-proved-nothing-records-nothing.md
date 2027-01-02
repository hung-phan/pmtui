---
id: decision-226
title: 2026-12-22 — an abort that proved nothing records nothing
date: '2027-01-02T10:58:16Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `JobScheduler::abort` routes both of its kills through a new `settled_kill`, which
refuses on `Killed::Unconfirmed`. The decider-consult reaps in `supervisor.rs` and `fallback.rs` are
deliberately NOT changed.

**Evidence, from the code rather than a reproduction.** `abort`'s own doc comment states its purpose:
it "terminates the unified terminal SO THE AGENT CANNOT KEEP EDITING". It then calls
`write_driver_end(… ExitReason::Failed …)`. An `Unconfirmed` kill means nothing answered at that
address, so on that path `abort` records an end for a terminal that may still be running and the
agent keeps editing — the same class of lie as publishing `cancelled` for a live child, which
"a kill nobody answered is not a kill" closed on the removal path.

**Refusing strands nothing, which is why this one is safe to widen.** Both callers already treat an
`Err` conservatively, and neither needed changing: `daemon/mod.rs:233` takes `.is_ok()` and KEEPS the
runner for a later retry, with a comment saying the residency hint is invalid "even if aborting an
in-flight worker fails and the runner must remain for a retry"; `:338` logs "could not stop old root"
and RETURNS rather than rebuilding a driver over a root it could not stop. The guard makes those two
paths reachable for a reason they were already written to handle.

Mutations: dropping the settled check, and leaving the loop session unguarded while keeping the
ephemeral worker guarded, each fail
`abort_refuses_when_nothing_proved_the_loop_session_was_killed`. `FakeDriver::unconfirmed_terminate`
is new and LEAVES THE SESSION ALIVE, because an `Ok` that killed nothing must still read as running.

**WHY THE OTHER FIVE CALLERS ARE LEFT ALONE, and this is the part a later change must respect.** The
backlog row names ten sites as one defect class. They are not one change. `fallback.rs:86` and
`supervisor.rs:615, :672, :684, :696` reap a short-lived DECIDER CONSULT, where acting on an
unconfirmed kill leaks a pane and may repeat a decision — it does not destroy work, answer a parent,
or record a session's end. That is a different cost, and widening a guard across ten sites on the
strength of one site's reasoning is what `docs/review-backlog.md` exists to stop. Each of the
remaining five wants its own evidence about what the wrong answer costs there.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

