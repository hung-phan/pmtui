---
superseded_by: decision-285
updated_date: '2027-01-02T11:35:24Z'
id: decision-272
title: 2026-12-29 — a job is removed under the broker lease, whoever asked
date: '2027-01-02T10:59:14Z'
status: superseded
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `session_ops::remove` itself takes the spawn-broker lease for a job row and holds it
across the kill, the receipt and the checkout. A caller that already holds the lease says so with
`Broker::Held`; everything else passes `Broker::Take`. An unopenable lock refuses as retryable, and
a held one refuses as terminal, naming the process to stop.

**Evidence:** the gate used to live only in the dashboard's `d` handler
(`src/bin/pmtui/app/lifecycle.rs`, `remove_project`). `pmtui-codex` found that
`session_cli.rs`'s `Verb::Remove` arm called `session_ops::remove` directly, so
`pmtui session --remove --yes` — which is also how a REMOTE row is closed, over ssh — ended a job
with no lease at all, free to race a broker mid-harvest on the same child. The same review found
the dashboard's own pre-check read a DIFFERENT registry snapshot from the one `remove` acts on, and
mapped an unreadable registry to "not a job" through `is_ok_and`. "the spawn broker gets a second
host, not a port" (2026-12-29) then made a second brokering process routine rather than
hypothetical, because `pmtui broker` runs with no dashboard.

**Alternative rejected:** copying the gate into the CLI arm. Two gates is how this defect was
built: each one reads its own snapshot, and the next entry point starts a third. Also rejected:
deleting the dashboard's pre-check and relying on the shared gate alone. It is not redundant —
`remove`'s `Err` arm clears the human's un-sent draft, which for a removal that changed nothing
deletes prose for a session that still exists.

**Consequence:** the dashboard's pre-check is an EARLY-OUT and not the gate, so a stale or
unreadable read there opens no hole; do not "fix" its `is_ok_and` by making it fail closed and
calling the job safe. `Broker::Held` is a claim about the lease, so derive it from
`is_spawn_broker()` and never from whether a row looked like a job: `flock` is per open file
description, so a second `try_acquire` inside the holder refuses ITSELF, which would make the
broker the one process unable to remove a job. The gate sits before `reach_for_removal`, so a
refusal kills nothing. Tested in `src/bin/pmtui/tests/session_ops.rs` by holding the real lock in
the test process, which contends exactly as another process does.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

