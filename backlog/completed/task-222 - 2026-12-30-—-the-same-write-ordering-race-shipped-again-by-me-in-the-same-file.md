---
id: TASK-222
title: >-
  2026-12-30 — the same write-ordering race, shipped again by me, in the same
  file
status: Done
assignee: []
created_date: '2027-01-02T11:04:42Z'
labels:
  - journal
dependencies: []
ordinal: 222000
workflow_history:
  - at: '2027-01-02T11:04:42Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the pmd-starts-a-drain end-to-end test waits for the job's summary line instead
of reading the log once.

**Why** — it failed in CI on a DOCS-ONLY pull request. The receipt goes terminal when the child's
work ends; the harvest writes what it achieved afterwards. The log at failure held
`draining: 1 request(s) are mid-phase` and the unknown-outcome line, but not yet the summary. So the
assertion raced one write against a later one — THE SAME MISTAKE `has_checkout` was added to fix one
pull request earlier, in this same file, which I wrote two pull requests ago and did not apply to my
own new test.

**Evidence** — the CI log above. It passes locally either way, which is why it shipped: the
devbox wins this race and a shared runner loses it. `cargo test --test integration a_due_task_runs
-- --ignored` passes here, and a green CI run is the confirmation.

**Follow-ups** — every assertion in `tests/integration/scheduler_server.rs` that reads a file
immediately after a state change is suspect for the same reason. The file's own convention is
`wait_until`; the exceptions are what to look at.
<!-- SECTION:FINAL_SUMMARY:END -->
