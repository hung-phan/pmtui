---
id: TASK-210
title: 2026-12-29 — the dashboard creates and shows daily appointments
status: Done
assignee: []
created_date: '2027-01-02T11:04:29Z'
labels:
  - journal
dependencies: []
ordinal: 210000
workflow_history:
  - at: '2027-01-02T11:04:30Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a `3 Scheduler` view and the `t` field write `config.json`'s `schedule`.

**Why** — an appointment has to be created and seen from the dashboard.

**Evidence** — `cargo test`, `clippy -D warnings`, `tests/coverage_test.sh`, and the ignored real-tmux suite (79 passed).

**Follow-ups** — pmd stamps a missed day too, so the view reads `fired today` for it. A paused row still
reads `next HH:MM`.
<!-- SECTION:FINAL_SUMMARY:END -->
