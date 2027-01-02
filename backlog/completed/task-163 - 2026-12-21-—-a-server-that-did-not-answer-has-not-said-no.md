---
id: TASK-163
title: 2026-12-21 — a server that did not answer has not said no
status: Done
assignee: []
created_date: '2027-01-02T11:03:42Z'
labels:
  - journal
dependencies: []
ordinal: 163000
workflow_history:
  - at: '2027-01-02T11:03:43Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `tmux::Liveness` and `Driver::liveness`, the real driver classifying tmux's own
stderr, a `FakePane` arm that can report silence, and the three destructive readers moved off
`is_alive`: the orphan sweep's final answer for a rowless receipt, the harvest's retirement probe,
and the cancel.

**Why** — the last row of three that v0.4.7 shipped with. A review raised it as a `Driver` contract
gap and I sized it wrong twice over: I called it the most mechanical of the three, and it turned out
`is_alive` has about thirty callers whose meaning would change. The additive route costs nothing and
leaves the ordinary offline display alone.

**Evidence** — measured against real servers, four distinct tmux answers, and `can't find session`
is the only one that proves absence. Five tests, each mutation-verified, one of them against real
tmux because the wording is tmux's. Reverting each reader to `is_alive` reddens its own test, and
making the classifier call every non-zero exit a server's "no" reddens the real-tmux one.

**Follow-ups** — the caller-side `unwrap_or(true)` mitigations are gone from these three readers; the
other ~27 `is_alive` callers are unchanged and still two-valued, which is correct for them.
<!-- SECTION:FINAL_SUMMARY:END -->
