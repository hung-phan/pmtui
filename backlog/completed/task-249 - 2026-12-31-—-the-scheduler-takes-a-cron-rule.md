---
id: TASK-249
title: 2026-12-31 — the scheduler takes a cron rule
status: Done
assignee: []
created_date: '2027-01-02T11:05:09Z'
labels:
  - journal
dependencies: []
ordinal: 249000
workflow_history:
  - at: '2027-01-02T11:05:10Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`ScheduleEntry.at_sod` becomes `cron`, a five-field expression; `SchedulerState.fired_day` becomes
`fired_at`, an occurrence instant. Both migrate at the serde edge, so no file is rewritten and
`--at HH:MM` keeps working as sugar for `M H * * *`.

- `src/schedule/cron.rs`, new and pure: the five fields as bitmasks, `last_at_or_before` /
  `next_after`, and `civil_from_days` written out longhand because this crate has no date
  dependency. 16 tests.
- `schedule::due` answers about the LATEST occurrence only, so the catch-up policy — at most one
  missed run, never a backlog — falls out of the shape instead of needing a counter. It stops
  catching up at the midpoint to the next occurrence, which is what keeps an hourly rule from
  firing 09:00 a minute before 10:00.
- `occurrence_id` hashes the instant. On the day key, `*/10 * * * *` published six identical
  request ids an hour and the broker's claim folded them into one child.
- The `3` tab splits into NEXT (the next occurrence, on the viewer's clock) and WHEN (the rule, as
  its own machine stores it). `schedule::in_zone` and `day_shift` are deleted: they converted a
  clock face because that was all an `at_sod` entry had, and an instant needs no such thing.
- `--cron` beside `--at` on `pmtui schedule`, reported by whichever name the caller typed.

Five mutations run against the new logic — the day key restored, the midpoint clamp removed, the
high-water mark reduced to equality, the legacy latch under-stamped, and the `at_sod` migration
dropped — and each killed a different test.

Informed by a read of `kirodotdev/KiroCrew`'s scheduler: their per-occurrence keying confirmed the
latch change, and their stamp-at-run-end, DOM/DOW default, tagged union and jitter were each
rejected with the reason recorded. → `docs/decisions.md`, "a scheduled occurrence is keyed by its
instant, not by its day".
<!-- SECTION:FINAL_SUMMARY:END -->
