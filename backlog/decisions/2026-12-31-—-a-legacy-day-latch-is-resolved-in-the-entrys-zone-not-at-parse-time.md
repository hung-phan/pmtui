---
id: decision-307
title: >-
  2026-12-31 — a legacy day latch is resolved in the entry's zone, not at parse
  time
date: '2027-01-02T10:59:59Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `SchedulerState` keeps BOTH `fired_at` and the legacy `fired_day`, and converts neither
at parse time. `SchedulerState::spent_before(id, zone)` resolves a day index to the last instant of
that local day IN THE ENTRY'S ZONE, which the fire loop knows and serde does not. `spend` writes
both keys. The cron parser reads a field's FIRST CHARACTER for the OR rule, a bare number with a step
spans to the top of its field, the occurrence search runs 2,940 days, and an occurrence always fires
while the clock is inside the minute it names.

**Evidence: six defects, all found by `pmtui-codex` running code against the first version, and all
reproduced here before being fixed.** The branch was not reverted, because the shape was right and
each defect was local; this entry answers "a scheduled occurrence is keyed by its instant, not by its
day" (2026-12-31) on the points it got wrong.

1. **The serde migration was wrong in both directions, and could not be made right.** Over-stamping
   a day index to "the end of that day in the easternmost zone" lost TWO midnights for a
   `0 0 * * *` entry at UTC+14: days D+1 and D+2 both read as spent, because the +14h padding
   reached past the next local midnight. Under-stamping let a spent day fire again at a western
   offset the CLI accepts. Both follow from the same fact — A DAY INDEX ONLY MEANS SOMETHING IN A
   ZONE, and `SchedulerState` has no zone, because the zone is per-entry. So the conversion moved to
   where the zone is in hand. Reproduced exactly: `due` answered `Idle, Idle, Fire` across three
   consecutive local midnights.
2. **A stepped star restricted a date field.** `dom == "*"` made `*/1` restricted, so
   `0 0 */1 * mon` OR'd every day of the month with every Monday and fired DAILY. Checked against
   `cronnext`, which answers the next Monday. Vixie cron tests the field's first character; so does
   this now. `Display` had to follow, because expanding `*/2` to its list produced a different
   expression — and a full range must still NOT print as `*`, since `0-6` is restricted.
3. **`5/10 * * * *` was silently accepted as `5`.** The step was discarded, so a ten-minute rule
   became an hourly one with no refusal anywhere. THE SUBAGENT THAT WROTE THE PARSER REPORTED THIS
   FORM AS REJECTED WITH A MESSAGE, and no such rejection existed — a reminder that a delegated
   report is a claim, not a result.
4. **A four-year search bound could not cross a century.** 2100 is not a leap year, so `29 2` skips
   2,920 days from 2096 to 2104; `last_at_or_before` answered `None` for every instant between, and
   `due` read that as `Idle` for ever.
5. **The midpoint rule dropped a run inside its own minute.** `0,1 9 * * mon` fired at 09:00:30 and
   was `Missed` at 09:00:31, because the gap to 09:01 is 60 seconds. An expression names a MINUTE,
   so a sweep anywhere inside it is on time; the midpoint now applies only past that floor.
6. **A corrupt `fired_day` panicked pmd.** `i64::MAX * 86_400` overflowed in debug, on a file anyone
   can hand-edit. Saturating throughout.

**Rejected: reverting the branch.** The user's standing rule is to go back to the last good state
rather than stack a fix on a bad one. It does not apply here: the instant-keyed latch, the per-
occurrence request id and the NEXT/WHEN split were all confirmed correct by the same review, and six
local defects in new code are patches on a sound shape rather than a wrong one.

**Consequence:** `fired_day` is now written for ever, not as a migration but as a ROLLBACK
CONTRACT — a build downgraded to the day index reads that key and nothing else, so dropping it would
make every task re-fire once. It costs one integer per entry. `pmtui-codex` measured the duplicate
by running the old and new sweeps against one scratch registry and finding two request files.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

