---
id: decision-275
title: 2026-12-29 — a scheduled task's host is its registry, not a field on the task
date: '2027-01-02T10:59:17Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** remote support for the scheduler adds no field to `ScheduleEntry`. The host is simply
where the file lives: every machine owns its own `<registry>.schedules.json`, and its own pmd fires
its own entries. The sweep and the broker therefore do not change at all. The dashboard FETCHES a
far host's entries over ssh and DELEGATES every remote write to that host's own `pmtui schedule`,
exactly as a remote row's session verbs are delegated today.
→ `docs/DESIGN.md`, "Lifecycle"; "a scheduled task belongs to a folder, and firing one makes no
session" (2026-12-29).

**Evidence:** `pmtui-codex` confirmed from the source that a fresh ssh invocation of the far
`pmtui` can read and write that file with ZERO session rows, no dashboard and no resident pmd. That
is what makes the cheap shape correct rather than merely convenient: nothing has to run on the far
host for an edit to land. It still needs a broker to CLAIM what its pmd publishes, which is a
separate fact and must be reported separately.

**Alternative rejected:** a `host` field on the entry. It would put one machine's pmd in charge of
deciding what runs on another, which contradicts "a remote row's writes belong to its host", and it
would make the sweep and the broker host-aware for no gain.

**Consequence — the traps, each one codex named from the source:**

- **The far host interprets the task, not this one.** The folder is validated and completed THERE,
  and `HH:MM` is THAT machine's local time. Completing a path locally would schedule a folder that
  may not exist on the host, and reading the time locally would fire at the wrong hour.
- **Key everything by OWNER**, meaning (ssh target, registry, entry id). Two machines can mint the
  same `sched-<nanos>` id; that is harmless on disk because each reads only its own file, and a bug
  the moment a selection, a form, a confirmation or a pending reply is keyed by id alone. The label
  is display-only. → the same rule as `RowKey = (host, id)`.
- **A failed or unsupported remote list is UNKNOWN, not empty.** An old binary or a dropped
  connection must never erase good cached rows, and host selection must still offer a host with zero
  entries. → "Silence is not death" in `docs/DESIGN.md`.
- **A create needs its own stable operation id.** A lost ssh reply followed by a retry otherwise
  mints two schedules.
- **`Space` sends an absolute enable or disable, never a toggle.** A toggle is not safe to retry.
  On a lost reply, reconcile by listing; never blind-retry a create or a toggle.
- **The write is bound to what the person SAW.** Capture target, registry, id and the expected values
  when the form or the confirmation opens, and have the far host compare them under its own
  schedules-file lease. Never resolve an old chip against the current selection, or against a host
  that has been renamed or repointed. `opened_with` (`src/bin/pmtui/app/schedule.rs`) only suppresses
  fields nobody touched; two people editing the SAME field, and deleting an entry somebody else is
  editing, still need a stated conflict policy.
- **A transport failure is not a verdict.** ssh 255 and a far command's refusal are different
  answers, and remote stdout is bounded and validated at the reader.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

