---
id: TASK-209
title: 2026-12-29 — `pmtui broker`, the spawn broker with no dashboard
status: Done
assignee: []
created_date: '2027-01-02T11:04:28Z'
labels:
  - journal
dependencies: []
ordinal: 209000
workflow_history:
  - at: '2027-01-02T11:04:29Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — new `pmtui broker [--registry] [--socket]` (`src/bin/pmtui/broker_loop.rs`).
`d` on a job row refuses in a process that does not hold the spawn-broker lock. Also repaired the
base commit: a dangling doc comment in `display.rs` failed clippy, and `src/schedule.rs` had not
been committed.

**Why** — a spawn request waited for a dashboard to be open.

**Evidence** — `cargo test`, clippy and the new `tests/broker_headless.rs`. NOT run: a real tmux
session with a real agent under `pmtui broker`.

**Follow-ups** — nothing starts the broker yet; `pmd` could.
<!-- SECTION:FINAL_SUMMARY:END -->
