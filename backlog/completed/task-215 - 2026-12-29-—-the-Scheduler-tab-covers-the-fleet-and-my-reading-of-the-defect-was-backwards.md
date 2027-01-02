---
id: TASK-215
title: >-
  2026-12-29 — the Scheduler tab covers the fleet, and my reading of the defect
  was backwards
status: Done
assignee: []
created_date: '2027-01-02T11:04:34Z'
labels:
  - journal
dependencies: []
ordinal: 215000
workflow_history:
  - at: '2027-01-02T11:04:35Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `3` lists this machine and every configured host. Its title names the scope, each
row carries its owner in a HOST column, and every remote write is delegated to that host's own
`pmtui schedule` with the task as it was shown. `fetch_schedules` reads a far list over ssh.

**Why** — the far machine reported that its tab 1 showed this host's rows while tab 3 said
`no scheduled tasks`, with fleet-wide counts in the header above a single-machine list.

**I briefed that backwards.** I called it a lying header. `counts()` in `render/status.rs` already
walked all of `app.projects`, remote rows included, so the header was fleet-wide the whole time and
the LIST was the single-machine half. Making the list fleet-wide removed the mismatch and
`render/status.rs` needed no change. The agent that built it found this and said so rather than
following the brief.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test` (3417 passed, 0 failed), the same with the
decider hidden from `PATH`, `cargo audit`, `tests/repo_contract_test.sh`, `tests/install_sh_test.sh`,
and the ignored real-tmux leg (81 passed, 788s). 21 mutants were applied to production code and all
21 were killed, including: a failure erasing cached rows, `Space` becoming a toggle, a write using
THIS machine's registry, a delete resolving against the CURRENT row rather than the one shown, an
op-id minted per attempt, and any JSON being read as a schedule answer. The tab was rendered under
real tmux at 80, 100 and 120 columns, empty, mixed, and with a host gone unreachable after a good
listing.

**Follow-ups** — a delegated write runs inline, so a keypress aimed at a slow host blocks the
dashboard for up to ssh's `ConnectTimeout`; `Space` now pays what every delegated verb already paid.
The far list is read once per tab-open and once after each write, so somebody else's change to a far
schedule appears when you leave the tab and return. Both are in `docs/review-backlog.md`.
<!-- SECTION:FINAL_SUMMARY:END -->
