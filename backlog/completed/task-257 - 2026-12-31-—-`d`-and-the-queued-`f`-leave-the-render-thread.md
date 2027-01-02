---
id: TASK-257
title: 2026-12-31 — `d` and the queued `f` leave the render thread
status: Done
assignee: []
created_date: '2027-01-02T11:05:17Z'
labels:
  - journal
dependencies: []
ordinal: 257000
workflow_history:
  - at: '2027-01-02T11:05:18Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`--remove` was the last verb running its ssh inline, so removing a remote row froze the dashboard
for up to 8s. It now dispatches: `dispatch_removal` records the row on the `WriteSlot`, and the
drain retires that row's message draft only when the far answer APPLIED. The draft decision had to
move with the write, because `Delegation::Dispatched` is returned before the far host has said
anything.

`fork_for_row` dispatches too. `--fork` had two entry points and only `request_fork` was converted,
so the queued path still froze. Both share one gate per far session now.

Mutations run: clearing the draft on any answer, and clearing it at dispatch time, each fail
`a_far_side_failure_keeps_the_draft_it_did_not_deliver`; reading the selection instead of the
queued key fails `a_queued_fork_never_follows_the_selection_onto_another_machine`, which the drain
change could otherwise have made vacuous.

`delegate_for_id` is down to one caller, `--answer`/`--stop`.

→ `docs/decisions.md`, "a dispatched removal retires its draft in the drain, not at the call".
<!-- SECTION:FINAL_SUMMARY:END -->
