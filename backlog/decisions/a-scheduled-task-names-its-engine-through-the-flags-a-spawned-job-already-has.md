---
id: decision-345
title: a scheduled task names its engine, through the flags a spawned job already has
date: '2027-01-02T11:00:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01. Asked for by the human: the scheduler could not choose claude, codex, or a model.

**The gap was two lines wide.** `SpawnArgs` has carried `agent` and `model` since spawn existed, and
`pmtui spawn` has exposed `--agent` and `--model`. Only `scheduler::fire` dropped the choice: it
built `SpawnArgs { message, dir, ..default() }`, so every scheduled job took the host default.

**Chosen: the SAME flags, parsed by the SAME function.** `schedule_cli` calls
`spawn_cli::parse_agent` rather than validating an engine name of its own, so one product has one
way to name an engine and the two surfaces cannot drift.

**THE ATTRIBUTES HAD TO GO ON `Wire`, NOT ON `ScheduleEntry`.** The struct carries
`#[serde(from = "Wire", into = "Wire")]`, so a field attribute on `ScheduleEntry` itself is INERT —
serialization routes through `Wire`. A subagent implementing this found it and said so; the naive
version would have passed every test that reads an entry back and still written `"agent": null` into
every schedules file, which is precisely the new key an older reader must not see. Proved by
mutation: dropping `skip_serializing_if` makes `a_task_with_no_choice_writes_no_key_for_it` print the
offending document.

**Optional with a default, for the reason the whole-list entry gives.** A required field is how a
pre-cron build broke on `at_sod`: serde fails a `Vec<Entry>` as a unit, so one entry made a host's
whole task list unreadable. An unknown key is ignored, so adding optional keys is the safe
direction. → `docs/decisions.md`, "an old build refuses the whole list, and that is the safe
failure".

**A SKEW HAZARD THAT IS NOT NEW AND IS NOT FIXED.** `Wire` has no `deny_unknown_fields`, so a NEW
dashboard sending `--edit --expect {…,"agent":"codex"}` to an OLD host has that key silently
ignored there. The comparison then SUCCEEDS and the old host writes the entry back WITHOUT the
engine. The failure is a dropped field rather than a refusal, which is the worse shape. It applies
to `tz_offset_secs` today and to every optional field this file will ever gain, and it cannot be
fixed from the new side: only the old reader could refuse, and it does not know the key exists.
Recorded so nobody reads the optional-field rule as making skew free.

**NOT DONE: the Scheduler view has no field for either.** A task created with `n` takes the default,
which is its behaviour today and not a regression. `docs/SPEC.md`, `docs/INTERFACES.md`,
`docs/GUIDE.md` and the `pmtui-schedule` skill all say so rather than leaving a person to discover
it. The form is a fixed 72 columns with three fields and a focus cycle, so adding two is its own
change.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

