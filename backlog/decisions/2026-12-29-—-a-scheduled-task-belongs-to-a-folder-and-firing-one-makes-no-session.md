---
id: decision-274
title: >-
  2026-12-29 — a scheduled task belongs to a folder, and firing one makes no
  session
date: '2027-01-02T10:59:16Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** a scheduled task is `ScheduleEntry { id, folder, at_sod, task, enabled }` in
`<registry>.schedules.json`, which pmtui writes. pmd reads it, spends the day in
`<registry>.scheduler-state.json`, which pmd writes, and publishes a job request carrying
`SpawnArgs.dir = folder`. A broker starts it, the job reports and exits. No session is involved at
any point. The per-session schedule is REMOVED, not kept beside it.

**Evidence:** the first design made a schedule an attribute of a session, and the owner tested it on
their own machine and rejected it: *"i try the tap 3, but it looks ugly. also why do it starts with
other session directly? I shouldn't see those info since i haven't do any scheduling. i should go
there and see a scene where i can create new scheduling task in a folder."* The screen they saw was
three rows of em-dashes, an empty Task column, every row reading `needs Autopilot (m)`, and
22 blank lines. The model was the defect, not the rendering: a schedule could exist only on a
session that already existed AND was on Autopilot, so the tab had to list every session to have
anything to hang a time on. The owner's own earlier framing already said this and the first design
built past it: *"It may not be a session, but it will start a task and quickly stop it after the
task is done."*

`SpawnArgs.dir` already names a child's directory (`src/spawn/request.rs`), so the folder model
needed no new request shape — which is the measurement that made the rewrite cheap rather than a
second system.

**Alternative rejected:** keeping both, a folder list and a per-session schedule. The owner was
offered it and chose folder entries alone. Two records that look alike and behave differently is
what produced the screen they rejected. Also rejected: a fake parent session id on the request. The
entry id is used instead, nothing resolves it to a row, and the broker's orphan-receipt path
already answers a receipt whose parent is absent.

**The commit point is the sweep's READ of the entry list**, not the moment the job starts. An edit
saved between that read and the state lock still publishes the text the sweep read. Re-reading under
pmd's lock would only narrow the window, because pmtui saves under the schedules file's OWN write
lock and not pmd's. A save is therefore not live revocation of a sweep in flight. What IS live is the
folder: the broker re-checks that an enabled entry names it, so withdrawing a folder stops a request
that was already published.

**Consequence:** the latch lives in a file pmd owns, keyed by entry id, and a write lease on it is
what makes at-most-once hold across PROCESSES — one pmd owns one socket, so two can run on one
registry and both would otherwise read the same unspent day. The lease test must hold the lock with
the day UNSPENT: with a stamp already written, `schedule::due` answers `Idle` and a sweep holding no
lock looks just as quiet, which left an earlier version of that test green against a removed lease.
Every scheduler path is a SIBLING of the registry, so a second registry is a second scheduler and
two fleets cannot spend each other's days. `src/schedule.rs` is unchanged and still carries the
high-water latch and the one-hour window → "a spent day is a high-water mark, and Autopilot is read
at the stamp" (2026-12-29).

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

