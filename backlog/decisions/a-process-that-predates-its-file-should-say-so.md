---
id: decision-321
title: a process that predates its file should say so
date: '2027-01-02T11:00:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31. A role holder keeps its lease for a PROCESS LIFE. Replace the binary, change a file
schema, and the running process keeps parsing the new file with the old structs. Every scheduled
occurrence then fails and the fleet looks alive.

**Measured, on a live fleet, as five dead firings.** `pmtui broker --drain` started 16:59:59 and
held the spawn-broker lock. The binary was replaced at 19:09:59. The dashboard rewrote the schedules
file in cron form at 19:12:56. The occurrences at 19:15, 19:20, 19:25, 19:30 and 19:35 all failed
against a file the installed binary parsed correctly on demand. Nothing escalated.

**Chosen.** `selfexec::running_a_replaced_binary()` — `identity(/proc/self/exe)` against
`identity(current_exe())`. `/proc/self/exe` is a magic link the kernel resolves to the RUNNING image
even once that file is unlinked, so the two stats answer "what I am" and "what is there now" with no
baseline to capture and no clock. Verified against a really-replaced binary BEFORE the code was
written: `33:33669057` running against `33:33669062` on disk, with `readlink` reporting `(deleted)`.

**ON THE FAILURE PATH, NEVER ON A TIMER**, and DIAGNOSTIC ONLY. `scheduler::stale_code_hint()` is
appended where a read has already failed, which is rare. It decides no cleanup and ends no process,
which is the only reason reading `/proc` is acceptable at all — see "an address proves nothing about
a server, and /proc proves nothing about another namespace", where exactly this signal was measured
answering wrongly across a pid namespace.

**Alternatives rejected.** (1) Compare mtimes — `install.sh` renames a staged download into place, so
the inode is the honest signal and mtime invites a clock. (2) Stamp a schema version in the file — it
answers only for files pmtui owns, and the failure is about the PROCESS. (3) Make the holder exit
when it notices — it may be mid-phase, and `broker_loop`'s handover already covers a lease someone
else wants.

**Consequence.** `false` whenever either stat fails, so no healthy fleet is told to restart. The true
arm cannot be tested in-process: it needs the runner's own executable replaced. It rests on
`identity`, which `a_renamed_binary_is_a_different_file` pins, and
`an_intact_binary_is_not_reported_as_replaced` pins the arm that must never fire.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

