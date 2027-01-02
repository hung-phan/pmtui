---
id: decision-339
title: a standing scheduler fault is logged once
date: '2027-01-02T11:00:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01 (2026-12-31 where it was measured; the journals are dated in UTC so newest-first holds
across machines).

**Chosen:** pmd keeps the problems of its last sweep and logs only the ones that are new. A problem
that clears and returns is logged again.

**Evidence:** with an unreadable schedules file, pmd wrote one identical line per 500ms sweep: 39 in
20 seconds, about 170,000 a day. That buries the line a person needs and fills the disk.

**Rejected: a timer that repeats the line at an interval.** It adds a clock and a period to choose,
and the last line in the log already states the fault.

**Rejected: comparing inside `keep_schedules`.** It is a pure sweep over the files it is given, and
the memory belongs to the loop that prints.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

