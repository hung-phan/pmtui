---
id: TASK-267
title: >-
  2026-12-31 — codex's fourth pass: the fixes hold, and I stopped at the
  documented limits
status: Done
assignee: []
created_date: '2027-01-02T11:05:27Z'
labels:
  - journal
dependencies: []
ordinal: 267000
workflow_history:
  - at: '2027-01-02T11:05:28Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-codex` ran a real CLI against a real `--drain` on a private tmux. The handover works:
ordinary removal succeeded in 428ms with the marker absent and the row cleared; against a
deliberately stopped drain it returned 3 after 3908ms with the row retained, and the retry succeeded
once the drain was back. The executable-replacement re-check passed too — `false` before, a non-empty
restart hint after an atomic rename — so the hint that never fired now fires. `state_off` confirmed
as ordinary ink and bold.

Two reproducible limits remain in the single shared yield marker. Two waiters overwrite each
other's, and whichever gives up first clears it for everyone: A published and paused, B overwrote
and timed out and cleared, and A then spent a further 3805ms retrying and returned 3 with a willing
drain still holding the lease. And `SIGKILL` skips the cleanup, so a killed waiter's marker lingers
to the 60s age bound and a fresh drain hands over with nothing waiting.

**I did not fix them, and that is the point of this entry.** Neither lost a job. The sound fix is
codex's: one per-registry waiter lockfile, a SHARED `flock` held by each waiter and a non-blocking
EXCLUSIVE probe by the drain, which fails exactly while a waiter lives — no `/proc`, no
read-then-unlink, and it works where `/proc` does not. `rustix` already has the primitive and
`src/lease.rs` already wraps it. But it needs the DASHBOARD to hold its lock across frames, and this
would be my THIRD revision of a mechanism I have already broken once in this session. It is a change
of its own, with its own review. Both limits and the four-second budget are documented at the code
and in the backlog with codex's measurements.

Also corrected: the wait is a budget, not a progress guarantee. 40 attempts carry 39 sleeps.
<!-- SECTION:FINAL_SUMMARY:END -->
