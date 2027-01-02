---
id: TASK-111
title: '2026-12-15 — #138 merged with its coverage gate red; this restores it'
status: Done
assignee: []
created_date: '2027-01-02T11:02:49Z'
labels:
  - journal
dependencies: []
ordinal: 111000
workflow_history:
  - at: '2027-01-02T11:02:50Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — tests for `daemonctl::start_pmd_here` (now a thin wrapper over
`start_pmd_beside`, which takes the executable so a test can point it at a stub `pmd`), the far
create's fallback for an older pmtui, and the far steering read's failure and size-bound paths.

**Why** — #138 was merged while CI's `tests` job had failed: every test passed, but
`bin/pmtui/daemonctl.rs` was at 73% regions against the 95% gate. My merge command chained the
merge after a check listing instead of after a passing result.

**Evidence** — the new tests pass; a local coverage run (Homebrew LLVM, so comparative only)
puts `daemonctl.rs` and `remote_ops.rs` above 95%. CI's gate is the verdict.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
