---
id: TASK-280
title: >-
  2027-01-01 — two Scheduler tests failed on macOS because of the machine, not
  the product
status: Done
assignee: []
created_date: '2027-01-02T11:05:41Z'
labels:
  - journal
dependencies: []
ordinal: 280000
workflow_history:
  - at: '2027-01-02T11:05:42Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Run on macOS against `7f9bc4b`. Of the three tests the backlog row names, two pass. The ghost test
still failed: it read 60 characters of the Folder row, and a macOS temp folder needs 62. The frame
shows `/alpha/` drawn in full. It now reads to the cell's border.

`a_distant_occurrence_keeps_the_next_column_inside_its_budget` failed too. It expected UTC `00:00`
where the frame draws the viewer's zone, and it wanted the temp folder drawn whole at 80 columns.
It now sets the zone and uses `/far/work`. Both pass under Los Angeles, UTC and Kolkata time.

Also seen working on macOS for the first time: a real pmd fired a cron rule with date fields, and the
LAST column read `done`.
<!-- SECTION:FINAL_SUMMARY:END -->
