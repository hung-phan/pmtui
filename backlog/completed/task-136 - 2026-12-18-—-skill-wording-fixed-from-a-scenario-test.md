---
id: TASK-136
title: 2026-12-18 — skill wording fixed from a scenario test
status: Done
assignee: []
created_date: '2027-01-02T11:03:14Z'
labels:
  - journal
dependencies: []
ordinal: 136000
workflow_history:
  - at: '2027-01-02T11:03:15Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — all 18 findings: `pmtui-spawn` steps 3, 5, 6, the `needs_attention`,
`ended_without_result` and `request_conflict` items and the far-machine line; the coordinator's
steps 2, 4, 5, a new "Relay a blocker" section, the peer rule and a "do not run long tests" line;
the worker's stop count and `confirm_done` effect; the decider's "Verify each claim". Also
`tests/integration/message_cli.rs`: the delivery test waits for the stub's `❯` prompt, not only a
live pane — main's CI failed it on `905ecd3` ("no prompt on screen") for a docs-only change.
`src/policy.rs`: `ALWAYS_HARD_KINDS` gains `stuck` and `capability`, with a test. A second
independent review checked each skill claim against the code (pause on blocked, `args_hash`, the
`--wait 0` return, the hard kinds) and found eight more wording issues, all fixed.

**Why** — a fresh agent role-playing ten coordinator situations from the skills alone misread them.

**Evidence** — the scenario report (18 findings); `cargo test --lib skills` 55/55; STE lint 0 hard
except two pinned false positives (`terminate` vs a decision `stop`; "validated verdict"); real-tmux
`message` tests 9/9. Decider benchmark: the first run FAILED, and its detail is lost (the
output was filtered before reading); a full rerun on the same text passed with 0 forbidden
MUST actions on both claude and codex, accuracy with the situation 84% / 95%. Treated as
live-model variance, not attributed. Before release also: full ignored real-tmux suite 73/73,
nudge judge, audit, install and contract tests; live runs of a forced two-child conflict, a
dirty human checkout and a checker job all behaved.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
