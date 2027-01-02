---
id: TASK-185
title: 2026-12-22 — a kill on a stranger is not a kill
status: Done
assignee: []
created_date: '2027-01-02T11:04:04Z'
labels:
  - journal
dependencies: []
ordinal: 185000
workflow_history:
  - at: '2027-01-02T11:04:05Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `reach_for_removal`'s `Endpoint::At(_)` arm verifies the ANSWERING SERVER against
the identity the launch recorded, through `attest`, before anything is killed. `attest` and `Attested`
widen to `pub(crate)` so the identity rule has one home. Scoped to `launch.server.is_some()`.

**Why** — a socket name is an address. `pmtui-codex` reproduced a removal taking a live job's checkout
against a stable replacement server at the same name, where the kill answered `AlreadyGone` and so
satisfied `kill_is_settled`. That predicate rules out silence and cannot rule out substitution.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1732 bin + 1389
lib + 38 + 19, 0 failed. Three mutations killed by three distinct tests. One of them found that the
scoping test was passing for the wrong reason: it used the shared `fixture()` row, which has no launch
and so never reaches the guarded arm, and it stayed green when the guard was widened to every launched
row. Rebuilt around a real chat child.

**The backlog row it closes, and what that row got wrong.** `session_ops.rs:911, :1004` — "manual
removal routes around the new safeguard" — is deleted: both of its actionable parts landed. Its stated
reason for surviving was that refusing an operator's explicit removal "needs a verb that forgets a row
while keeping its artifacts, which does not exist", and `pmtui-codex` answered that directly — ship
the refusal without it, and name the kept paths instead. 29 open rows.

**Follow-ups** — the probe-then-kill race is NOT closed: the kill opens a second connection. Its fix,
measured by `pmtui-codex` and reproduced here, is on the `terminate, request_stop` backlog row. The
forget verb stays refused, and this change does not need it.
<!-- SECTION:FINAL_SUMMARY:END -->
