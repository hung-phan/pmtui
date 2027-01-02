---
id: TASK-306
title: Remote status, preview and decision audit over ssh
status: Done
assignee: []
created_date: '2027-01-02T12:03:41Z'
labels:
  - milestone
dependencies: []
ordinal: 5000
workflow_history:
  - at: '2027-01-02T12:03:42Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A remote row shows a live working glyph measured from two captures, its real transcript with colours and wrapping, and says so when its pane is gone instead of loading forever. Pressing v fetches that host's own audit read-only, capped and newest-first, so a far host cannot exhaust the UI thread's memory. A quiet turn can still read as not working, and liveness comes only from a zero exit of the separate capture call.
<!-- SECTION:FINAL_SUMMARY:END -->
