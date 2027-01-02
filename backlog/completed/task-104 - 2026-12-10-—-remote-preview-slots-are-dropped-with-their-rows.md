---
id: TASK-104
title: 2026-12-10 — remote preview slots are dropped with their rows
status: Done
assignee: []
created_date: '2027-01-02T11:02:42Z'
labels:
  - journal
dependencies: []
ordinal: 104000
workflow_history:
  - at: '2027-01-02T11:02:43Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/remote/fleet.rs`: the poll thread evicts preview slots for sessions a
successful listing no longer names, and `forget` evicts a host's slots. The backlog row is deleted.

**Why** — the map kept every capture ever selected for the life of the dashboard.

**Evidence** — two new tests, one through a real poll thread and a stub ssh, red with either call
removed. A real pmtui against a stub `ssh` kept the selected preview across three polls.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
