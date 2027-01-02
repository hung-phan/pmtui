---
id: TASK-126
title: >-
  2026-12-18 — a new Autopilot session stuck at Claude's trust dialog now asks
  for you
status: Done
assignee: []
created_date: '2027-01-02T11:03:04Z'
labels:
  - journal
dependencies: []
ordinal: 126000
workflow_history:
  - at: '2027-01-02T11:03:05Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the Claude trust dialog is recognised in its newer "this folder adds skills"
layout, so an Autopilot session held at it reads "needs you" instead of "monitoring · working".

**Evidence** — found and verified on a real scratch conductor (registry and sockets of its own, the
v0.3.24 binaries): before, `held: busy` every wake and a green row; after swapping in this build's
pmd, "needs you · waiting on an interactive prompt: Quick safety check…" within a minute. A unit
test on the live layout, red with the old recogniser.
<!-- SECTION:FINAL_SUMMARY:END -->
