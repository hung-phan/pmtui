---
id: TASK-180
title: 2026-12-22 — a removal that could not kill went ahead and deleted everything
status: Done
assignee: []
created_date: '2027-01-02T11:03:59Z'
labels:
  - journal
dependencies: []
ordinal: 180000
workflow_history:
  - at: '2027-01-02T11:04:00Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `session_ops::remove` refuses on a failed `terminate` instead of discarding it
(`src/bin/pmtui/session_ops.rs`), with `remove_refuses_when_the_terminal_cannot_be_stopped`
(`src/bin/pmtui/tests/session_ops.rs`) and a `failing_terminate()` builder on the test fake
(`src/bin/pmtui/tests/mod.rs`). Reasoning in `docs/decisions.md`, "a kill that failed stops the
removal".

**Why** — `let _ = driver.terminate(session);` threw away a genuine failure exactly like an
already-gone session, and `drop_row` then published a final `cancelled`, purged the session state
subtree and pruned a clean checkout while the agent was still running. Exit 0, "removed".

**Evidence** — the defect is shown, not argued: reverting the guard makes the new test fail with
`Removed { warnings: [], state_kept: false, row_kept: false }` — the row dropped while the kill
failed. A second mutation, `Retryable` for `Terminal`, fails the `is_retryable` assertion. All 61
pre-existing `session_ops` tests passed before the guard was added, which is itself the finding: the
branch was covered by nothing.

I went into this wake intending to build the backlog row's own fix — separating `terminate`'s
collapsed outcomes — and an audit briefed WITHOUT my conclusion said that fix is second, not first.
Two things sit in front of it: this ignored `Err`, which needs no new API; and the fact that
`kill-session`'s stderr carries no server identity, so a perfectly reported outcome is still
`Liveness`-grade and `Liveness` is already superseded for destructive decisions with no production
caller left. It also pointed at `liveness` as the cautionary tale for the shape I was about to
propose: added as a defaulted additive method, now dead. That is the third time this window that
asking without supplying an answer returned something I would not have found.

**A note on where the test lives.** `src/bin/pmtui/tests/session_ops.rs` is included by `#[path]`
from the production module, so it is `crate::session_ops::tests` and NOT a descendant of
`crate::tests` — `PaneInner`'s private fields are unreachable from it, which is why every knob those
tests use is a method. `failing_terminate()` follows that, rather than widening a field.

Gates: `cargo fmt --check` clean, `cargo clippy --all-targets -D warnings` clean, `cargo test` 1726
bin tests 0 failed with failure NAMES captured, and the ignored real-tmux suite.

**Follow-ups** — `docs/review-backlog.md`'s "a kill that never reached a server reports success"
stays OPEN. This does not close it; it records why its own proposed fix is second.
<!-- SECTION:FINAL_SUMMARY:END -->
