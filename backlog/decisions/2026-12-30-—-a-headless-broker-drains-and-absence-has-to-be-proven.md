---
id: decision-281
title: 2026-12-30 — a headless broker drains, and absence has to be proven
date: '2027-01-02T10:59:25Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `pmtui broker --drain` runs the ordinary broker loop and stops once it owes the
registry nothing; pmd starts one whenever scheduled work is outstanding, at most once in 60s. Both
processes ask ONE question, `spawn::debt::outstanding_in`.

**Why a scheduled task did not run without a dashboard.** pmd published a request and nothing ever
claimed it: the broker is a running dashboard or a hand-started `pmtui broker`
(`docs/SPEC.md`). The owner asked for the shape — "the draining broker that exits when there is
nothing left, so `d` keeps working".

**Why one shared definition of "finished".** The first brief for the pmd half said to start a drain
whenever the scheduler's request directory holds a request. The subagent that built it refused that
test from `spawn::RETENTION_SECS`: A REQUEST FILE OUTLIVES ITS ANSWER BY SEVEN DAYS, so a daily
task would leave pmd starting a drain every backoff window for a week after each run, and each one
would take the broker lease for as long as it took to decide it had nothing to do. The condition is
now the same durable debt the drain stops on, in one library module, because a second
implementation in pmd would be a second definition of done.

That test distinguishes three things a simpler one conflates. `Ready` is not an ending for a JOB —
the receipt goes final when the child came up, and the run is what happens next — but it IS the
whole of what a broker owed a CHAT child. `NeedsAttention` is outstanding for nobody: that launch
asked for a person, and a broker that waits for one never releases the lease, which is the failure
draining exists to avoid. And an unreadable session list or an unlistable requests directory is
DEBT, not emptiness: `App::refresh` loads the registry with `unwrap_or_default`, so read that way a
broker with ten running jobs looks finished.

**Why contention is an exit and not a wait.** A drain that cannot take the lease advances nothing,
so waiting only holds a second idle program open. `pmtui-codex` named the interleaving this leaves:
broker A scans empty, pmd publishes, drain B sees A's lock and exits, A exits, and the request is
stranded. pmd re-asking from durable state on every pass is what closes it — the launch is a
reconciliation, not a reaction to a publish, so it also recovers a crash between publishing and
launching.

**Alternative rejected:** `--once`. Already rejected under "the spawn broker gets a second host,
not a port" (2026-12-29) and still wrong for the same reason — a claim precedes every side effect,
so a one-turn broker can claim and exit before it launches. The debt is therefore only read after a
`refresh`, the pass that discovers requests, harvests children and answers orphan receipts.

**Consequence, and what this does NOT do.** `d` still waits while a scheduled job RUNS: the lease
is held for a process life (`app/spawning.rs`), so a drain harvesting an hour-long job blocks a
dashboard opened meanwhile. Draining frees the idle case only. `pmtui-codex` measured that a
cooperative hand-over needs a REGISTRY-scoped signal, because `takeover.rs`'s is socket-scoped, and
that it must never drop the lease inside a harvest or between a claim and its launch. That is a
separate change with its own evidence to gather, and it has a `docs/review-backlog.md` row.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

