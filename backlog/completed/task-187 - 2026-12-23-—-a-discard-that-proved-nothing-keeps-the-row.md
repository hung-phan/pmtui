---
id: TASK-187
title: 2026-12-23 — a discard that proved nothing keeps the row
status: Done
assignee: []
created_date: '2027-01-02T11:04:06Z'
labels:
  - journal
dependencies: []
ordinal: 187000
workflow_history:
  - at: '2027-01-02T11:04:07Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `fork_core::discard` refuses on `Killed::Unconfirmed` as well as `Err`. Corrects a
false claim in yesterday's entry and in PR #226: `fork_core.rs` DOES exist, at
`src/bin/pmtui/fork_core.rs`, and its line 523 is a real destructive caller.

**Why** — `discard` removes the staged row and the reserved state directory. Its own doc says a
terminal it could not stop keeps its row, because removing the row would hide a live process; an
`Unconfirmed` kill is that case wearing an `Ok`.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1733 + 1390 +
38 + 19, 0 failed, `repo_contract_test.sh` ok. One mutation, caught by
`a_fork_whose_kill_proved_nothing_keeps_its_disabled_row`.

**How the false claim happened** — the existence check used `src/bin/pmtui/app/fork_core.rs`, a path
the backlog row never gave. A wrong path reports "no such file" the same way a deleted file does.
`grep -rn "fork_core" src` finds it at once.

**Follow-ups** — four `supervisor.rs` decider reaps remain, deliberately; see the row.
<!-- SECTION:FINAL_SUMMARY:END -->
