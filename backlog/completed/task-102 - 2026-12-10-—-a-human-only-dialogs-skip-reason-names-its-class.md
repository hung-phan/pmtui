---
id: TASK-102
title: 2026-12-10 — a human-only dialog's skip reason names its class
status: Done
assignee: []
created_date: '2027-01-02T11:02:40Z'
labels:
  - journal
dependencies: []
ordinal: 102000
workflow_history:
  - at: '2027-01-02T11:02:41Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/job_engine/drive.rs` tests the dialog class before the authority marker
when it words the decider-skip reason. The backlog row is deleted.

**Why** — a permission dialog with `prod` in a wrapped head row was audited as "terminal authority
guard matched `prod`", which misnames why it went to a person.

**Evidence** — one new test, red on revert. Gates listed in the PR.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
