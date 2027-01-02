---
id: decision-285
title: >-
  2026-12-30 — a removal's fence is the registry write lease, not the broker
  lock
date: '2027-01-02T10:59:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `session_ops::remove` takes the registry write lease BEFORE the read it acts on, holds it
across the kill and every deletion, and hands it to `drop_row` instead of letting `drop_row` acquire
one. `retire` does the same. A lease that holds no lock refuses the removal as retryable
(`refuse_an_unlocked_deletion`), and a leased read that finds a job the pre-lease hint missed refuses
before any kill (`a_job_the_hint_missed`), because reaching for the broker lease at that point would
invert the lock order.

**Evidence:** the row "`remove` decides whether it needs the lease from its pre-lock snapshot" said
the fix was "re-read under the lease and refuse on disagreement". It cannot be: in the branch that
matters the lease is never taken. The `try_acquire` at `session_ops.rs` fires only when the
pre-lease snapshot ALREADY saw a job, and the dangerous transition is the reverse one.

I then proposed taking the BROKER lock before the read, and `pmtui-codex` refuted it with an
interleaving it reproduced on a scratch flock harness: broker B holds the broker lock, this
removal's probe fails, the read finds NO ROW — and a row that is gone legitimately falls through to
the kill — then B stages and launches a job at that id and root, and the kill lands on B's fresh
child. Winning the broker lock was never the dangerous case, so no broker lock could be the fence.
What staging and removal have in common is `Registry::update`, which is the registry write lease.

Codex also asked for `Registry::lease` to fail closed outright. IT MUST NOT, and that is measured:
"Every registry mutation takes a write lease" records proceeding unlocked on an unopenable lock as
the CHOSEN behaviour, with the rejected alternative named — "a dashboard that cannot pause a session
is worse than an unlocked write". So the refusal is the destructive caller's, through the new
`WriteLease::is_locked`, and every ordinary mutation keeps today's behaviour byte for byte.

**Alternative rejected:** taking the registry lease for the kill only, and letting `drop_row` take
its own for the deletions — two scopes with a gap between them is the bug this entry fixes, one
level down. Also rejected: re-staging the race in a unit test with threads. The guard it reaches is
a three-term rule, and a threaded re-stage would pin a timing window instead; codex reproduced the
race itself, and the rule is tested as a rule.

**Consequence:** a contended registry now refuses a removal WITH THE TERMINAL STILL ALIVE. The old
order killed the pane and only then hit the contended lease inside `drop_row`, so `d` reported
"nothing was changed" having already killed the agent —
`a_contended_lease_is_retryable_for_rename_and_remove_too` asserted that as a virtue ("a contended
registry cannot leave a pane nobody will ever reap") and now asserts the opposite. The refusal is
retryable, so the next attempt reaps it. The rule that a MISSING row still has its terminal reaped
rather than returning early is untouched: that kill simply happens under the lease now.
→ "the row we cleared is the row we kill".

Never reach for the broker lease while holding the registry lease. A broker mid-harvest holds the
broker lease and reaches for the registry, so the other order deadlocks.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

