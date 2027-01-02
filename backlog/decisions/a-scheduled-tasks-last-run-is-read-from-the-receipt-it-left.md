---
id: decision-335
title: a scheduled task's last run is read from the receipt it left
date: '2027-01-02T11:00:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, answering the limit stated in "a far job's transcript is fetched when a human looks at
it" (same day). That change let a human read a finished far job's transcript, and said plainly what
it could not reach: a job that SUCCEEDS is retired, which deletes its row and its `job.log`
(`docs/SPEC.md`'s outcome table). So for the commonest case of all — a nightly task that works —
there was nothing to read on any machine, and the Scheduler tab could say when a task runs NEXT
while never saying whether it had ever worked.

**Chosen.** The receipt outlives the row, so the tab reads that.

- `scheduler::last_run(registry, entry_id)` FINDS THE RECEIPT BY NAME, not by scanning.
  `occurrence_id_for` derives the request id from `(entry id, occurrence)` — the same derivation the
  supervisor publishes under — and `SchedulerState::fired_at` records the occurrence each entry last
  spent. One file read per task, and no attribution guesswork.
  The alternative was to scan the requests directory and match each receipt's `session.spawned_by`
  against the entry id. It is rejected because it CANNOT ATTRIBUTE A RECEIPT THAT NEVER GOT AS FAR AS
  A SESSION — `session` is `None` until a child launches — and a run that failed before launching is
  exactly the one a human most wants to see.
- A run is dated by ITS OCCURRENCE, not by `updated_at`. The column says which firing it reports on,
  and a retried receipt write would otherwise move what a reader takes for "when it ran".
- The column draws an OUTCOME WORD, not the receipt's state verbatim: `ended_without_result` is not
  a phrase for a column, and every in-flight state means one thing to a reader here — that this run
  has not finished. A task that never ran gets an em dash, exactly as NEXT does for a rule that will
  never fire.

**IT TRAVELS BESIDE THE LIST, NEVER AS A FIELD ON `ScheduleEntry`.** That struct is the ON-DISK
shape, and `schedule --edit --expect <entry JSON>` compares it VERBATIM against what the far host
holds. A field added to it would make every optimistic edit against an older host refuse, and would
be written into the schedules file besides. So `schedule --list` carries a parallel
`last_runs: BTreeMap<entry id, LastRun>`, which costs one join by id and breaks nothing. A task with
no run has NO KEY rather than a null, and an older host sends no map at all; both read as "nothing
to report", which is what the column draws for them anyway.

**The remote half came free**, which is why the document is where this lives: the dashboard already
pulls each far host's `schedule --list`, so no new verb, transport or round trip was needed.

**A FAR SUMMARY IS ANOTHER MACHINE'S AGENT TEXT, drawn in a column on this terminal.**
`bound_last_runs` clamps it and strips every control byte, bidi and zero-width character, exactly as
a far job's transcript is — and drops any run whose entry this answer did not also carry, so the map
cannot outgrow the list it is about however many keys a host sends. `bound_entries` has already
capped that list at `SCHEDULES_MAX`.

**Consequence.** The tests go through the REAL read path: the receipt is written at the id
`occurrence_id_for` derives, so they prove the receipt is FOUND rather than that a column can draw a
struct handed to it. A test seam would have proved the second and nothing about the first.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

