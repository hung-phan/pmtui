---
id: TASK-307
title: Cross-host messaging with pulled replies
status: Done
assignee: []
created_date: '2027-01-02T12:03:42Z'
labels:
  - milestone
dependencies: []
ordinal: 6000
workflow_history:
  - at: '2027-01-02T12:03:43Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A peer on another machine is addressed as id@host, and its reply is pulled from the far outbox and typed into the sender's pane through the same gate a human's send uses. The durable outbox is the queue and the ssh channel is opened by the dashboard side, so losing the channel costs latency and never a reply, but a reply arrives only while a dashboard runs. Spawn stays local, because a request is a file only that machine's dashboard claims.
<!-- SECTION:FINAL_SUMMARY:END -->
