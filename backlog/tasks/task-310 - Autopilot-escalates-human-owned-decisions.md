---
id: TASK-310
title: Autopilot escalates human-owned decisions
status: Done
assignee: []
created_date: '2027-01-02T12:03:45Z'
labels:
  - milestone
dependencies: []
ordinal: 9000
workflow_history:
  - at: '2027-01-02T12:03:46Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A draft whose effect needs a person, such as publish, merge, confirm_done, stuck or capability, reaches the human even when the worker labels it low risk, and the worker skill names those kinds. A repeat is recognised per decision by a fingerprint, so one batch is answered a stop at a time; a record with no fingerprint suppresses nothing and costs one extra prompt.
<!-- SECTION:FINAL_SUMMARY:END -->
