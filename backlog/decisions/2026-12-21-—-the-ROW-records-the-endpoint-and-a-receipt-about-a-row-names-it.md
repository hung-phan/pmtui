---
id: decision-209
title: 2026-12-21 — the ROW records the endpoint, and a receipt about a row names it
date: '2027-01-02T10:57:55Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `LaunchRecord.socket` (`Option<String>`, defaulted), written by `launch_child` in
  the SAME registry write as the `Attempted` transition. From `Attempted` onward the row's record
  is the authority on where a child runs; a receipt answers only for a row that has no endpoint, and
  only when it attests a LAUNCH (`receipt_attests_a_launch`: not `Pending`, `FailedBeforeStart`,
  `Staged` or `Claimed`, because those name the broker that STAGED the row and not where a child
  went). Anything else is `Endpoint::Unknown`, which is NOT proof of death.
  → `docs/superpowers/specs/2026-12-21-broker-host-port.md`, "Which endpoint wins".
- **Why the row and not only the receipt** — the receipt is best-effort and is REWRITTEN by whoever
  harvests the child, so it cannot be the record of where that child was put: a dashboard writing
  `self.socket` into every receipt it touches erases the endpoint of a child it merely inherited.
  Codex reproduced exactly that against two real tmux servers — dashboard A killed at Ready, and the
  eventual `Done` receipt named B. The row is written under the registry write lease, before the
  launch, and no other dashboard rewrites it.
- **Three readers, one resolver** — `row_socket` answers "what does a receipt about this row name"
  and never says unknown, because a receipt must name a socket and ours is the right guess for a row
  that records none. `launch_endpoint` answers "where do I probe or kill" and may say `Unknown`,
  which a destructive caller must not read as dead. `foreign_driver` is the single place that
  decides a socket needs its own driver, and an EMPTY socket means this one — the behaviour before
  either field existed.
- **Readiness and attach were readers too** — `observe_child` and the recovery promote both asked
  `agent_tmux` regardless, so an inherited half-launched child read as `NotLive` and was answered
  `outcome_unknown` while it worked; `attach_action` printed `tmux -L <ours> attach`, which answers
  "no such session" for a child on another server and reads to a human as a child that is gone. The
  socket now rides on `SpawnChild`, captured when the phase is built, because readiness reads a
  terminal frames later with no row in hand.
- **Alternative rejected** — threading the registry into the nine receipt-writing call sites so each
  could consult `launch_endpoint`. The row is already in hand at every one of them, and the field it
  needs is on the row.
- **Deliberately NOT done here** — removal (`session_ops::remove`) still kills on `agent_tmux`, so a
  row whose terminal is on another server is dropped and its terminal left running. That is the
  failure in the safe direction (nothing is killed that should live) and it needs the driver factory
  threaded through `session_ops`, which the spec's row-lifecycle theme moves below both binaries for
  the pmd port. It is listed there, not fixed twice.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

