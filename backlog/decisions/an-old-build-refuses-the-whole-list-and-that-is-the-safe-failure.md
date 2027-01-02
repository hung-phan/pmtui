---
id: decision-338
title: an old build refuses the whole list, and that is the safe failure
date: '2027-01-02T11:00:41Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, measured by the Mac session against a REAL 0.5.2 dashboard reading this 0.5.7 host —
the first time the version-skew contract has been exercised against an older build rather than a
fixture.

**What was measured.** With one daily task, 0.5.2's tab 3 drew the far row normally, `last_runs` and
all: an unknown field is ignored, which is the contract working. Adding `0 9-17/2 * * 1-5` beside it
made 0.5.2 draw NO far rows at all and report "devbox could not be reached (unreadable answer) — its
tasks are unknown". Removing only that task brought the daily row back.

**`ScheduleEntry::legacy_at_sod`'s own comment was wrong**, and said so in the source for weeks: "the
older build refuses that entry — which is the honest outcome". It refuses THE WHOLE LIST. `at_sod`
is required on a pre-cron build and serde fails a `Vec<Entry>` as a unit, so one entry without it
makes every entry in that document unreadable. The comment is corrected.

**Chosen: record it, do not work around it.** The Mac proposed sending non-daily rules under a
separate key so an old reader sees only what it understands. That is refused, and the reason is in
`docs/SPEC.md` in as many words: "A machine that cannot answer MUST NOT read as a machine with no
tasks." Omitting the unreadable entries would make a host with two tasks report ONE AS THE WHOLE
LIST — a lie about the fleet, and a worse failure than the one we have. An unreadable answer
reported as UNKNOWN is the safe failure and the one already specified.

There is no third option. A pre-cron reader cannot be told "there are two and you may read one",
because every field that could say so is a field it does not know.

**THE SERIOUS HALF IS THE DOWNGRADE, AND IT IS NOW MEASURED** — same day, by the Mac session,
against a real 0.5.2 pmd and WITH A CONTROL. Two isolated copies, each with the same daily task due
one minute later, both files written by 0.5.7. The control, holding the daily task alone, logged
"scheduled task sched-daily-control is due; its job is requested" and its receipt read `done`. The
mixed copy, with `0 9-17/2 * * 1-5` added beside it, was 49 seconds past the due time with no "is
due" line and no spawn request: THE DAILY TASK DID NOT FIRE. One entry a pre-cron build cannot read
stops every entry in that file, in pmd as well as in the dashboard.

It is not fully silent, which is the one mercy: `pmd.log` carries "the schedule list could not be
read: parse …schedules.json: missing field at_sod", and 0.5.2's own `schedule --list` prints the
same. But nothing on the dashboard says so, which is where a person looks.

**Consequence.** Cron arrived in the 0.5 line, so any non-daily rule postdates it by construction;
downgrading below that release is going back past the feature. That is an acceptable limit ONLY
because it is now written down, which it was not.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

