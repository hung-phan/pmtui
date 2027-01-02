---
id: TASK-14
title: 2026-12-05 — CI's own race found a listing parser that dropped a host's rows
status: Done
assignee: []
created_date: '2027-01-02T11:01:12Z'
labels:
  - journal
dependencies: []
ordinal: 14000
workflow_history:
  - at: '2027-01-02T11:01:13Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `remote::fleet::parse_document` requires both `registry` and `sessions`. With either defaulted,
  any json object read as "that host has zero sessions" and the poll CLEARED its rows.
- `App::plan_send` returns `Send` for a remote target before the local probe and the chat-lock
  check, and `App::deliver` now returns the host's own words so the status line is not overwritten
  by the local gate's receipt. The remote submit previously answered "no agent running".
- The gate tests' stub `ssh` answers a listing for `--list` and the session document otherwise, so
  the fleet's poll thread is no longer raced by a test.
- More tests: the failure families in `tests/session_ops.rs` (an unwritable root is terminal, a
  contended lease is retryable for rename and remove, a parent that left the list has no request
  directory), the `s` round trip on a remote row, the dispatch with no `--registry`, and the
  fleet's seeded preview.

**Why** — three of the previous entry's tests passed locally and failed in CI. The race was the
symptom; the cause was a parser that accepted anything.

**Evidence** — CI run `47509074483`: `build-lint`, `audit` and `real-tmux` green, `tests` red on
`a_refresh_merges_every_hosts_rows_into_the_one_list`,
`a_remote_rows_preview_shows_the_far_pane` and `the_selection_survives_a_tick_by_host_and_id`.
Local after the fix: lib 1238/0, bin 1260/0, integration 16/0, clippy 0.

**Follow-ups** — `takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock` failed
once under full parallel load and passed on rerun and in isolation; not diagnosed. `^u` still does
not clear a one-line `Field`.

---
<!-- SECTION:FINAL_SUMMARY:END -->
