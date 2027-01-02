---
id: TASK-243
title: 2026-12-31 — a scheduled time knows which clock it is on
status: Done
assignee: []
created_date: '2027-01-02T11:05:03Z'
labels:
  - journal
dependencies: []
ordinal: 243000
workflow_history:
  - at: '2027-01-02T11:05:04Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `ScheduleEntry.tz_offset_secs`; per-entry zone and per-entry day index in
`keep_schedules`; `in_zone`/`day_shift` in `src/schedule.rs`; `--tz-offset` on `schedule
--create/--edit`; the host's offset on the listing document and through `RemoteSchedules::Listed`;
`ScheduleRow.zone`; the tab and the form on the reader's clock; a `Time zone` Settings row; SPEC and
the journals.

**Why** — reported from use: a time typed for a UTC devbox meant 09:00 there, and the tab drew a
bare `09:00` for it beside a local `09:00` under one heading.

**Evidence** — two firing tests FAIL when the entry's own zone is ignored (verified): it fires at
02:00 UTC for a 09:00+0700 entry and stays idle at the machine's own 09:00. Render tests assert the
far row is drawn at 02:00 and that an unknown zone draws `09:00?`. 1939 bin + 1493 lib; real tmux
84/0 before the Settings row. The suite caught the Settings summary, which must fit 80 columns.

**Follow-ups** — a fixed offset is an hour out in a DST zone after a transition until the entry is
re-saved; `shortcut:` names when to upgrade to a zone name.
<!-- SECTION:FINAL_SUMMARY:END -->
