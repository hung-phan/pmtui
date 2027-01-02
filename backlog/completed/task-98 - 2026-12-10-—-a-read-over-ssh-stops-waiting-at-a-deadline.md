---
id: TASK-98
title: 2026-12-10 — a read over ssh stops waiting at a deadline
status: Done
assignee: []
created_date: '2027-01-02T11:02:36Z'
labels:
  - journal
dependencies: []
ordinal: 98000
workflow_history:
  - at: '2027-01-02T11:02:37Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `src/remote/fleet.rs`: `run_within(argv, max, stderr, deadline)`, `read_stdout` and `OVERDUE`.
  `run_bounded` is a read under `READ_DEADLINE` (30s), and `run_delegated_read` is new.
  `run_delegated` (writes) is unchanged.
- `--audit` and `--complete-dir` use the read form.
- The fixed backlog row "the size bound closed one axis of two" is deleted.

**Why** — a connected but silent far command froze that host's rows for the dashboard's life.

**Evidence**
- An independent review found that the first cut killed the late ssh. That would pile up stuck
  far sessions until `MaxSessions` locked the host out. It now stops waiting and refuses the
  same read until the late one ends. A second review found that per-argv keys let each ack
  token pile up its own; all of a host's acks now share one key.
- New tests in `src/remote/tests/fleet.rs`. The late-read test fails with the refusal removed.
  fmt, clippy and `cargo test` pass.
- Real binary against a stub host whose listing hung for 45s: one stuck process, the bar said
  `devbox ssh: still waiting on the last answer`, the rows were kept, and the host recovered.
- NOT run here: coverage and the ignored real-tmux suite; CI runs both on the PR.

**Follow-ups** — check the MaxSessions reasoning on a real host if a far command ever hangs.
<!-- SECTION:FINAL_SUMMARY:END -->
