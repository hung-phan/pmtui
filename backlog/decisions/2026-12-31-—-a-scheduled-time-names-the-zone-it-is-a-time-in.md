---
id: decision-304
title: 2026-12-31 — a scheduled time names the zone it is a time in
date: '2027-01-02T10:59:55Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `ScheduleEntry.tz_offset_secs` — seconds east of UTC that `at_sod` is a wall-clock time
in. `keep_schedules` resolves each entry in ITS zone and computes the day-index latch per entry;
the dashboard stamps the zone the person TYPED in; `schedule --create/--edit --tz-offset` carries it
to the owning host; the listing publishes each host's own offset for an entry that carries none; and
the tab draws every row on the reader's clock, with `+1`/`-1` for a day shift and `?` for a zone it
cannot know. A `Time zone` Settings row chooses between the system clock and UTC.

**Rejected: persisting an instant,** which is what the owner first proposed and is the classic
recurring-event mistake. An instant pins a moment; "every day at 09:00" is a wall-clock rule. Store
the instant and add 86400 and the task slides by an hour across a DST transition, which is the one
thing a daily alarm must not do. The pair `(at_sod, offset)` converts to an instant ON DEMAND, which
is what both firing and drawing need, and nothing has to be rewritten twice a year.

**Rejected: an IANA zone name,** which I recommended and the owner declined after the trade was
stated. A name survives a DST transition; a fixed offset does not, and fires an hour out until the
entry is re-saved. Correct all year for UTC and for any zone with no transitions, which covers the
case that prompted this — a laptop driving a devbox kept on UTC. Resolving a name would also need a
tz database, and this project has no date dependency at all (`clock.rs` hand-rolls epoch maths and
shells out to `date +%z`). `shortcut:` in `ScheduleEntry` names when to upgrade.

**Rejected: two answers collapsed into one.** `None` on an entry still means the owning machine's
zone, so an existing schedules file fires at exactly the same moment as before — the upgrade is not a
retiming. And a bare time from a host that publishes no zone is MARKED rather than converted:
reading it as if this machine's zone were that one's is the error the whole field removes.

**Consequence:** the day index is computed PER ENTRY rather than once per sweep. A day index only
means something in a zone, and two entries seven hours apart can be on different calendar days at
one instant, so a sweep-wide `today` would stamp one entry's latch with another zone's day — either
skipping a firing or allowing a second. The edit comparison also had to move into the viewer's space
on both arms: `base.at_sod` is stored in the entry's zone while the form holds the viewer's, so
comparing raw numbers would rewrite an untouched time on every save and restamp its zone with it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

