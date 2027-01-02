---
id: TASK-78
title: 2026-12-09 — Release v0.3.11
status: Done
assignee: []
created_date: '2027-01-02T11:02:16Z'
labels:
  - journal
dependencies: []
ordinal: 78000
workflow_history:
  - at: '2027-01-02T11:02:17Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Cargo.toml` and `Cargo.lock` to 0.3.11. Six commits since v0.3.10, four of them
user-visible.

**Why** — the user-facing fixes in it are worth shipping rather than sitting on `main`:

- A row's budget is measured in COLUMNS, so a CJK or emoji label no longer overflows into rows that
  are drawn nowhere; the `/` switcher reserves the host chip before truncating the identity; and the
  report-debt clock pauses while a human holds the pane, so the dashboard stops accusing an agent of
  silence while someone is sitting in its terminal.
- The hard floor sees a marker after an acronym (`AWSCredentials`) and is no longer broken by
  invisible characters, so a decision that needs a human reaches one.
- The Remote-hosts list and the create-directory confirmation pad in columns, so a wide-glyph host
  label no longer pushes the state word off the row.
- Every ssh form carries the keepalive on the master connection, so a half-open channel no longer
  freezes a host's rows, outbox and acks for the life of the process; and every ssh answer is
  bounded on the READ rather than after the whole thing is on the heap.
- The step and job transcript is tailed rather than re-rendered whole every frame, and pmd answers
  2 for every usage error.

**Evidence** — `cargo build --locked` green after the bump (the lockfile was refreshed with
`--offline` first, then re-verified under `--locked`). The suites were green on each PR and in CI
for all six commits.

**Follow-ups** — 9 backlog rows, none of them release-blocking.

---
<!-- SECTION:FINAL_SUMMARY:END -->
