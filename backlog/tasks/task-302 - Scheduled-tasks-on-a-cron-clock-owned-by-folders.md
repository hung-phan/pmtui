---
id: TASK-302
title: Scheduled tasks on a cron clock, owned by folders
status: Done
assignee: []
created_date: '2027-01-02T12:03:37Z'
labels:
  - milestone
dependencies: []
ordinal: 1000
workflow_history:
  - at: '2027-01-02T12:03:37Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Scheduler tab creates, edits, deletes and enables tasks that run in a chosen folder on a five-field cron rule, with --at HH:MM as sugar. A task needs no session and a firing makes no session: the host is where the schedule file lives, and that host interprets the folder and the local time. Each task carries its own zone and optional engine and model, the tab shows NEXT, WHEN and the last run, and agents manage tasks through the pmtui-schedule skill.
<!-- SECTION:FINAL_SUMMARY:END -->
