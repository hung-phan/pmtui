---
id: TASK-303
title: Scheduled work runs with no dashboard open
status: Done
assignee: []
created_date: '2027-01-02T12:03:38Z'
labels:
  - milestone
dependencies: []
ordinal: 2000
workflow_history:
  - at: '2027-01-02T12:03:39Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
pmd starts a headless draining broker whenever scheduled work is outstanding, at most once a minute, so a due task runs with nobody looking. A dashboard that wants the broker lease gets it back through a yield request, and the draining broker adopts a newly installed build at a frame boundary. The lease is held for the process life, so a key pressed on a job row waits while that job runs.
<!-- SECTION:FINAL_SUMMARY:END -->
