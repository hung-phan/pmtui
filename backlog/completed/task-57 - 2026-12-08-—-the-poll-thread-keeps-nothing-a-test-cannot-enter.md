---
id: TASK-57
title: 2026-12-08 — the poll thread keeps nothing a test cannot enter
status: Done
assignee: []
created_date: '2027-01-02T11:01:55Z'
labels:
  - journal
dependencies: []
ordinal: 57000
workflow_history:
  - at: '2027-01-02T11:01:56Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/remote/fleet.rs`: the channel's thread spawn moved out of `poll`'s loop
into `start_serve_channel`. Two tests in `src/remote/tests/fleet.rs` cover the channel's own tail
(`serve_channel` reaps its child when the far side exits) and the guard the thread clears on the
way out. No behaviour change.

**Why** — the per-file coverage gate failed on this file alone, and the uncovered regions were the
Arc clones the thread body needs. Cloning them inline put two dozen regions inside a closure no
test enters; cloning them in a named function puts the same code where a test can call it. This is
the `apply_capture` pattern again, and it is now the fourth extraction out of that thread.

**Evidence** — on the devbox (Linux + rustup + `cargo-llvm-cov`, which reproduces CI's regions
figure to every decimal) `bash tests/coverage_test.sh` exits 0, with `remote/fleet.rs` at
regions=96.85% functions=100.00% lines=98.06% — from 93.79%/98.65%/95.27% on the previous commit.
Locally: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and the
`remote::` tests (91 passed). The macOS coverage number was NOT read: without the LLVM rustc wrote
the profiles with, its per-file regions disagree with CI's.

**Follow-ups** — PR #75's other checks (`build-lint`, `audit`, `tests`' 1457 unit tests,
`real-tmux`) were already green on `97aaa33`; the gate was the only failure. Open from the previous
entry and unchanged: a claude pane silent through a long tool call still reports `working: null`,
and a host whose pmd owns a non-default socket needs an `env PMTUI_SOCKET=` prefix on `--list`.

---
<!-- SECTION:FINAL_SUMMARY:END -->
