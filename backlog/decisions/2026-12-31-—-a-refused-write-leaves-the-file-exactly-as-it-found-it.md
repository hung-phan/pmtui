---
id: decision-311
title: 2026-12-31 — a refused write leaves the file exactly as it found it
date: '2027-01-02T11:00:04Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `update_schedules`'s closure REPORTS whether it changed anything, and a `false` leaves
the file's bytes untouched. `Applied::Already` and `Applied::Refused` both answer `false`. A
`ScheduleEntry` whose rule is a plain daily time serializes `at_sod` ALONGSIDE `cron`.

**Evidence: this was a merge blocker, and `pmtui-codex` named it that.** `update_schedules`
serialized unconditionally after its closure, so a REFUSED `--edit` still rewrote the file in
whatever shape this build emits. Measured against the INSTALLED pre-cron v0.5.3 binary: a valid
`at_sod` file, one refused edit (exit 1, `changed:false`, the winner's text intact), and that CLI
then answered exit 1 "missing field at_sod" on its own registry — for a write it had just been told
did not happen. `Already` had the same shape: a retry rewrote the file it was reporting as unchanged.

**The second half is worse, because it needed no contention at all.** A new dashboard serializes its
normalized base for `--expect`, so every delegated edit and delete sent the new shape; the pre-cron
CLI refused that JSON with exit 2 on a task-only edit with NO competing write. Cross-version edit and
delete were simply impossible, not merely racy.

**`M H * * *` IS AN `at_sod`**, exactly and without loss, so an entry spelling a plain daily time now
carries both fields and neither build is lied to. A rule naming anything else has NO honest `at_sod`,
omits it, and an older build refuses that entry — which is the right outcome, because firing `*/15`
once a day at an invented hour is worse than refusing it. `Cron::daily_sod` is the inverse of
`scheduler::daily_at`, asserted over every minute of the day.

**Rejected: emitting `at_sod` for the first occurrence of any rule.** It would let an old build read
every entry and fire a quarter of them wrongly. A loud refusal beats a silent wrong hour.

**Rejected: comparing serialized bytes before and after the closure.** It reads as the general fix
and is not one: an unchanged entry still serializes differently from the legacy text it was read
from, so the write would still happen and the schema would still drift.

**Consequence:** every write path now states whether it changed anything, which also made two latent
no-op writes explicit — a second `y` on a delete that finds nothing, and `Space` re-asserting a value
the file already holds.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

