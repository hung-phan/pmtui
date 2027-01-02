---
id: TASK-250
title: 2026-12-31 — six cron defects a peer found by running it
status: Done
assignee: []
created_date: '2027-01-02T11:05:10Z'
labels:
  - journal
dependencies: []
ordinal: 250000
workflow_history:
  - at: '2027-01-02T11:05:11Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-codex` reviewed the cron branch against real code and `cronnext`, and found six bugs the
local suite, real tmux and the coverage gate all passed over. Each was reproduced here first, then
fixed, then mutation-checked.

- The serde latch migration is gone. A day index means nothing without a zone, and the zone is
  per-entry, so `SchedulerState::spent_before(id, zone)` resolves it in the fire loop instead. The
  old over-stamp lost TWO local midnights at UTC+14.
- `*/1` in a date field no longer restricts it: the OR rule reads the field's first character, as
  Vixie cron does, so `0 0 */1 * mon` is every Monday and not every day.
- `5/10` now spans to the top of its field instead of silently meaning `5`. The subagent that wrote
  the parser had reported this form as REJECTED; it was not.
- The occurrence search runs 2,940 days, because 2100 is not a leap year and `29 2` skips 2,920.
- An occurrence fires while the clock is inside the minute it names, before the midpoint rule
  applies. `0,1 9 * * mon` was dropping its 09:00 slot at 09:00:31.
- A corrupt `fired_day` no longer panics pmd through integer overflow.
- `fired_day` is written alongside `fired_at` so a rollback still sees a latch.

Two of my first six mutation probes SURVIVED, and both were my tests being too weak rather than the
fixes being wrong: the leap-day test measured 1,460-day gaps that a four-year bound clears, and the
rollback probe never applied because `cargo fmt` had reflowed the line it matched. Both rewritten,
and all six now kill a test. → `docs/decisions.md`, "a legacy day latch is resolved in the entry's
zone, not at parse time".
<!-- SECTION:FINAL_SUMMARY:END -->
