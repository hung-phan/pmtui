---
id: TASK-208
title: 2026-12-29 — pmd publishes a session's scheduled run
status: Done
assignee: []
created_date: '2027-01-02T11:04:27Z'
labels:
  - journal
dependencies: []
ordinal: 208000
workflow_history:
  - at: '2027-01-02T11:04:28Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/job_engine/appointment.rs` is new: each tick of an Autopilot row checks
`Config::schedule`, stamps the day, and publishes one spawn request. `docs/SPEC.md` "Guarantees for
a Spawn Request" now allows that. See `docs/decisions.md`, "pmd publishes a scheduled run as a
spawn request" (2026-12-29).

**Why** — the schedule record existed and nothing fired it.
<!-- SECTION:FINAL_SUMMARY:END -->
