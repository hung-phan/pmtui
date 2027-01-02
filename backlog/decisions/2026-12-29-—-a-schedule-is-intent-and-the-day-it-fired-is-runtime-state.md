---
id: decision-271
title: 2026-12-29 — a schedule is intent, and the day it fired is runtime state
date: '2027-01-02T10:59:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
An appointment spans the ownership line in [Ownership and writes](DESIGN.md#1-ownership-and-writes),
so it is stored as TWO records rather than bent into one.

- `state::Config::schedule` holds the appointment. `pmtui` is the only writer of `config.json`, and
  pmd ALREADY reads it at the top of every tick into the `config` it hands to `drive`, so the
  supervisor reading a human's intent costs no new read, no new file, no `ProjectPaths` entry and no
  purge entry. The cadence dial already works exactly this way.
- `job::AgentLoopState::schedule_fired_day` holds whether it has fired today. pmd is the only writer
  of `state.json`, through `save_ledger_inner`, which the source calls "The ONE ledger writer in this
  engine".

NEITHER FILE GAINS A SECOND WRITER, which is the whole reason for the split. Putting both halves on
one record would have given either the dashboard a write to runtime state or the supervisor a write
to the human's own file. The registry entry was considered and rejected for the same reason: pmd
holds no registry write path at all today, and `Registry::lease` returns an UNLOCKED lease when the
lock file cannot be created, which would silently un-atomic a latch that must be exact.

**THE TIME IS SECONDS OF DAY, NOT AN INSTANT.** A stored `next_at` drifts by an hour across a DST
change and keeps firing at the wrong clock time until a human retypes it. Seconds-of-day is ONE
representation of "when", and the occurrence is derived at read time. The UTC offset is NOT derived at
read time: `clock::local_utc_offset_secs` reads it once and caches it. After a DST change, a
long-running pmd or dashboard stays an hour off until it restarts.

**THE LATCH IS A LOCAL DAY INDEX, NOT A TIMESTAMP.** Three nights the machine slept through collapse
to one firing on the day it wakes, rather than three at once. Only equality and ordering of the index
matter, so its origin is arbitrary.

**The decision is a pure function, in `src/schedule.rs`.** Given an appointment, a latch, an instant
and a UTC offset, `due` answers `Idle`, `Fire` or `Missed` with no I/O and no clock, so it is a test
table rather than a thing that waits on wall time. That matters because two processes must answer it
IDENTICALLY: the dashboard renders the time and pmd decides when it has come, and a disagreement
fires an appointment at an hour the tab never showed. `local_utc_offset_secs` and `parse_utc_offset`
moved out of the pmtui binary into `src/clock.rs` for the same reason.

**`Missed` sends nothing.** Past a one-hour grace the day is stamped and no work starts: a 09:00 task
that arrives at 23:00 is worse than silence, because a human reads the hour it ran as the hour it
mattered. The hour is a judgement and not a measurement. The grace bounds PUBLICATION only: a
published request waits for a broker with no time limit, so its job can start hours later.

**The latch is stamped BEFORE the work is published**, so a crash between the two loses ONE firing.
Stamping afterwards would risk publishing on every 500ms sweep for ever. Losing one is the direction
to be wrong in.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

