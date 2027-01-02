---
id: decision-273
title: >-
  2026-12-29 — a spent day is a high-water mark, and Autopilot is read at the
  stamp
date: '2027-01-02T10:59:15Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `schedule::due` returns `Idle` when `today <= fired_day`, not only when they are equal,
and `keep_appointment` refuses before stamping anything unless the config it just read says
`Tier::Autopilot`.

**Evidence:** both holes were driven live by `pmtui-codex` against the commit that introduced them.

For the latch, it fired days 1 and 2, deleted the request files, restarted pmd and moved the clock
back to day 1 — and measured a SECOND published request for a day already spent. Equality alone is
not at-most-once: it assumes a clock that only moves forward, and a laptop carried west, an NTP
correction or a VM restored from a snapshot all break that assumption. `src/schedule/tests.rs`
covers both, and reverting to `==` fails `a_clock_moved_backwards_does_not_re_fire_a_spent_day` and
`moving_west_does_not_re_fire_a_spent_day`.

For the tier, `pmd_drives_row` reads the tier early in the sweep (`src/daemon/mod.rs`) and the tick
re-reads the config later (`src/job_engine/mod.rs`), and `keep_appointment` tested neither. Codex
drove a tick whose freshly read config said Standard and measured one published request — a row the
human had taken OFF Autopilot starting work on its own.

**Alternative rejected:** clearing `schedule_fired_day` whenever the clock looks wrong. The stamp
is the only record that a day is spent, and the cases that move a clock backwards are exactly the
cases where re-firing is the harm. Also rejected: trusting the daemon's earlier tier read. The
fresher read is the authority, because the human flipped the dial in between.

**Consequence:** a Standard row spends NO day, so re-enabling Autopilot inside the one-hour window
still fires. Do not "simplify" `today <= fired` back to equality, and do not move the tier check
after the stamp. THE VIEW KEEPS THE SAME RELATION: `render/schedule.rs` compared the stamp with
`==`, and codex's second pass measured the result — stamp at day 2, clock at day 1, 08:00, a 09:00
appointment, and the column read `next 09:00` for a day `due` had already suppressed. One relation
on both sides or the two drift again. Both are mutation-checked:
`a_config_that_says_standard_publishes_nothing_and_spends_no_day` in
`src/job_engine/tests/appointment.rs` fails when the guard is removed.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

