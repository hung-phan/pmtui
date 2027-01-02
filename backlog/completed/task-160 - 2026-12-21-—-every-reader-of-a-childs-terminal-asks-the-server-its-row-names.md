---
id: TASK-160
title: 2026-12-21 — every reader of a child's terminal asks the server its row names
status: Done
assignee: []
created_date: '2027-01-02T11:03:39Z'
labels:
  - journal
dependencies: []
ordinal: 160000
workflow_history:
  - at: '2027-01-02T11:03:40Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `LaunchRecord.socket`, written with the `Attempted` transition; `Endpoint`,
`receipt_attests_a_launch`, `launch_endpoint`, `row_socket` and `foreign_driver`; `SpawnChild.socket`;
`terminal_running` (a free function in `spawning.rs`, replacing `App::fork_terminal_running`, which
the fork path had stopped using); and the readers themselves — the nine receipt-writing sites, the
orphan sweep, the retirement and cancel probes, `observe_child`, the recovery promote, and
`attach_action`.

**Why** — step 1 and 2 of the host-port spec, which the human asked for together. Recording the
socket on the receipt (the previous entry) fixed the probe and left the WRITES wrong: a dashboard
that inherited a child rewrote the child's receipt to its own socket, which is the loss codex
reproduced against two real tmux servers.

**Evidence** — three new broker tests, each mutation-verified. Reading `agent_tmux` in
`observe_child` and the recovery promote reddens the first two with "left: pm-test, right:
am-elsewhere"; returning `&self.socket` from `row_socket` reddens the same two on the receipt's
socket and the attach argv; treating an empty socket as foreign reddens the third, which asserts the
factory is never called for a row that records no endpoint. Full suite serially: 1378 lib, 1665 bins,
0 failed. Removal is NOT fixed — see `docs/decisions.md`, "the ROW records the endpoint, and a
receipt about a row names it".

**Follow-ups** — the cancel state machine against the attested endpoint (step 3), the admission
census, and the three tests the spec names that still do not exist: handover at capacity, the
five-child case asserting the view and registry, and `A exits → pmd acquires → dashboard B returns`.
<!-- SECTION:FINAL_SUMMARY:END -->
