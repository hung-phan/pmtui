---
id: TASK-188
title: 2026-12-23 — a reaped count means a kill this process made
status: Done
assignee: []
created_date: '2027-01-02T11:04:07Z'
labels:
  - journal
dependencies: []
ordinal: 188000
workflow_history:
  - at: '2027-01-02T11:04:08Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — both reapers in `daemon/reap.rs` count only `Killed::Confirmed`.

**Why** — `.is_ok()` counted `Unconfirmed` as reaped. I had recorded this as not worth fixing;
`pmtui-codex` refuted the reasoning — listing the sessions moments earlier proves only that the pane
existed then.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1732 + 1391 +
38 + 19, 0 failed, `repo_contract_test.sh` ok. Two mutations, and the second survived the FIRST
version of the test: scripting a kill that reaches no server excludes `Unconfirmed` and `AlreadyGone`
alike, so a `kill_is_settled` filter passed. The test now also scripts an answering server that names
the target absent.

**Follow-ups** — `pmtui-codex`'s observation-layer finding at `supervisor.rs:672` is recorded on the
`three more readers collapse silence` row; it is not a kill-path problem and must not be fixed as one.
<!-- SECTION:FINAL_SUMMARY:END -->
