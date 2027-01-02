---
id: decision-288
title: >-
  2026-12-30 — a deleted task stays deleted, because an entry cannot be its own
  replay record
date: '2027-01-02T10:59:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `Schedules` gains `deleted: Vec<String>`, the ids a delete removed, bounded to the newest
`REMEMBERED_DELETIONS` (64) by `Schedules::remember_deletion`. `--create` refuses an id in that
record, naming it: "was created and then deleted; use a new --op-id to schedule it again".

**Evidence:** reproduced by `pmtui-codex` on a scratch registry while answering a different question.
`create(X)`, `delete(X)`, then a delayed identical `create(X)`: all three exit 0 with
`changed: true`, and the entry is BACK. `schedule_cli.rs` says "THE OPERATION ID IS THE RECORD", but
the record it reads is the ENTRY, and a delete removes it, so the duplicate takes the `None` arm. The
harm is not a stale message — a resurrected task FIRES on schedule, so a human gets a job they
deleted.

**Alternative rejected:** a timestamp per id with a retention sweep, on the `spawn::RETENTION_SECS`
precedent. The window this guards is the gap between a create being DISPATCHED and LANDING — seconds,
bounded by ssh — so a count is enough and needs neither a clock nor a second schema field. 64 would
need that many deletions inside one ssh round trip to evict a live id. Recorded as a `shortcut:` at
the constant with the condition for upgrading it.

Also rejected: letting the duplicate answer `Already`. The task is not there, so that is its own
lie; the refusal says what happened and what to do.

**Consequence:** reusing an `--op-id` as a NAME now fails after a delete. That friction is
deliberate and lands only on a CLI caller: the dashboard mints a fresh op-id when the form opens
(`app/schedule.rs`), so a human recreating a deleted task is never refused. A loud refusal beats a
task returning silently.

This is also the PREREQUISITE for moving delegated writes off the render thread. Today a single
dashboard cannot reach the bug, because the inline write freezes the UI between dispatch and landing;
two CLI callers or two hosts already can, and one dashboard would the moment writes go async.
→ `docs/review-backlog.md`, "A delegated write blocks the dashboard, and the freeze is LOAD-BEARING".
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

