---
id: TASK-107
title: 2026-12-11 — the top bar keeps `n`'s label when `Switch` has to go
status: Done
assignee: []
created_date: '2027-01-02T11:02:45Z'
labels:
  - journal
dependencies: []
ordinal: 107000
workflow_history:
  - at: '2027-01-02T11:02:46Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render/status.rs`: a middle tier in `top_controls`, so `Switch` sheds before
`n`'s label.

**Why** — at 100x28 the Tasks tab's top bar read `/  ·  n`: one column short of both labels. The
same band exists on the Sessions tab at about 91-97 columns.

**Evidence** — a new chrome test, red on revert. The gallery at 80, 100 and 120 columns.

**Follow-ups** — `tests::takeover::takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`
failed once in a full `cargo test` and passed 3/3 alone; recorded in `docs/review-backlog.md`.
<!-- SECTION:FINAL_SUMMARY:END -->
