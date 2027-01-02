---
id: decision-252
title: 2026-12-23 — a forged done-signal can lie, and still cannot delete
date: '2027-01-02T10:58:48Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** The forgeable done-signal row stays RECORDED with its bound traced, rather than being
fixed by a layout migration.

**Evidence, checked in the code rather than reasoned from it.** `Attested::may_prune` is
`matches!(self, Attested::ThisLaunchIsGone)` (`app/spawning.rs:217`) — ONE verdict, and that verdict
comes from the server-identity attestation, not from the done-signal. The harvest passes it straight
into the destructive step: `self.finish_job_row(&row, &endpoint, verdict.may_prune())`
(`app/spawn_harvest.rs:189`), with `note_server_doubt` recording the kept row when it is false. So
the blast radius of a forged signal is a WRONG PUBLISHED ANSWER, which is bad, and NOT a deleted
checkout, which would be unrecoverable. Uncommitted work is not reachable from this defect.

**Why not fix it properly now.** The proper fix is a layout migration: move per-step artifacts out
of the row's own state dir into a dashboard-owned runtime dir (`remote::host::control_dir` is the
precedent), touching `ProjectPaths`, `spawn_step`, the harvest and every layout test. That is a
large change whose payoff is bounded by the paragraph above. Recording the bound is the honest
alternative, because the next reader's first question is "can this destroy my work?" and the answer
is now written down with the two line numbers that prove it.

**Rejected.** Fixing it by widening `may_prune`, or by trusting the signal's own directory. Both
move the authority to the thing being forged.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

