---
id: TASK-289
title: 2027-01-01 — a skills audit found three wrong instructions
status: Done
assignee: []
created_date: '2027-01-02T11:05:50Z'
labels:
  - journal
dependencies: []
ordinal: 289000
workflow_history:
  - at: '2027-01-02T11:05:51Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-coordinator` and `pmtui-worker` read CRITICAL on skills.sh, from one rule the audit itself
scores at medium. We dispute it on both, and the coordinator half is backwards: the instruction it
calls concealment exists because a reason would be invented, measured in December. The worker now
says whose choice Autopilot is, which is what its text was actually missing.

Reviewing the skills against the code found three instructions wrong on their own terms: the
coordinator classified a stop by who asked rather than by what the answer would authorize, it said a
queued request is absent from `--status` when the product emits `unclaimed`, and `pmtui-spawn` told a
worker to conclude from two polls that no dashboard is running.
→ `docs/decisions.md`, "a security audit found three wrong instructions, and one finding we dispute".
<!-- SECTION:FINAL_SUMMARY:END -->
