---
id: TASK-242
title: 2026-12-31 — a row carries its own identity, and the guarded verbs compare it
status: Done
assignee: []
created_date: '2027-01-02T11:05:02Z'
labels:
  - journal
dependencies: []
ordinal: 242000
workflow_history:
  - at: '2027-01-02T11:05:03Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `instance_id` on `ProjectEntry`, minted by create, fork and broker staging;
`Registry::migrate_instance_ids` under a lease it checks is held; `instance_id` on `SessionSummary`;
capture at `d` and at `s` carried through `ConfirmTarget`, `UiMode::Confirming`, `keys.rs`,
`remove_project` and `SendTarget`; `--expect-instance` on `session --remove` and `--message`;
`Refusal::Stale`; a startup stamp in `main`. SPEC, DESIGN and INTERFACES.

**Why** — SPEC already promised that a removal changes nothing if a new session took that id and
folder first, and the code did not keep it. `keys.rs:496` forwarded only the key and the session, so
`y` acted on whatever answered to that id.

**Evidence** — `confirming_a_removal_after_the_row_was_replaced_kills_nothing` is codex's local repro
and FAILS with the guard removed (verified): replacement row gone, state gone. The local send test
fails the same way and asserts nothing was typed. Mutations also killed: ignoring the entry's own
token, and clearing the draft on an identity refusal. 1939 bin + 1492 lib; real tmux 84/0.

**Follow-ups** — a later release drops the legacy asset name; the runtime lock root still says
`agent-manager`. Both are backlog rows.
<!-- SECTION:FINAL_SUMMARY:END -->
