---
id: TASK-254
title: 2026-12-31 — the merge blocker was backward compatibility
status: Done
assignee: []
created_date: '2027-01-02T11:05:14Z'
labels:
  - journal
dependencies: []
ordinal: 254000
workflow_history:
  - at: '2027-01-02T11:05:15Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Fifth `pmtui-codex` round, and the first to find something that had to be fixed BEFORE merge rather
than after. Its broker race check came back clean: three real-tmux rounds, two drains per request,
exactly one engine invocation each, including a round that killed the winning broker after the child
started.

- `update_schedules` serialized unconditionally, so a REFUSED edit rewrote the file in this build's
  shape and the installed pre-cron v0.5.3 CLI then failed on its own registry. The closure now
  reports whether it changed anything, and `Already`/`Refused` leave the bytes alone.
- A plain daily rule serializes `at_sod` alongside `cron`, because `M H * * *` IS an `at_sod`. That
  fixes the second half, which needed no contention: every `--expect` went out in the new shape and
  a legacy far host refused it outright, so cross-version edit and delete were impossible.
- A rule with no honest `at_sod` omits it, so an old build refuses that entry rather than firing it
  at an invented hour.

One pre-existing defect backlogged rather than fixed here: a still-open form loses text typed after
a successful write, because it closes on a tag alone where the composer requires a tag AND a text
match. → `docs/decisions.md`, "a refused write leaves the file exactly as it found it".
<!-- SECTION:FINAL_SUMMARY:END -->
