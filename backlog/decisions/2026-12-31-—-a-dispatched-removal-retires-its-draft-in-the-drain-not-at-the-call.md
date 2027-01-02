---
id: decision-313
title: >-
  2026-12-31 — a dispatched removal retires its draft in the drain, not at the
  call
date: '2027-01-02T11:00:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen.** `WriteSlot` carries `clear_draft_on_success: Option<RowKey>`, and the drain drops that
row's message draft only when the far host's own answer APPLIED. `remove_project` calls
`dispatch_removal`, which is the only caller that sets the field; every other slot sets `None`.

**Evidence.** `--remove` was the last verb still running its ssh on the render thread, so `d` froze
the dashboard for up to ssh's `ConnectTimeout` (8s). It could not simply move to `dispatch_for_id`,
because its caller BRANCHED ON THE ANSWER to decide whether the row's typed prose survived, and
`Delegation::Dispatched` is returned before the far host has answered anything. Two mutations prove
the placement: clearing on any answer (`if true &&`) and clearing at dispatch time both fail
`a_far_side_failure_keeps_the_draft_it_did_not_deliver`, which pins that exit 3 — a contended far
lease, with NOTHING written — keeps the draft.

**Alternative rejected.** A `clear_draft: bool` on `dispatch_for_id` itself. That makes every one of
its eight call sites assert something about drafts it has no business asserting, and the `RowKey`
still has to be carried, because `refresh` moves the selection between the dispatch and the answer.

**Also landed.** `fork_for_row` dispatched too. `--fork` had TWO entry points — `request_fork`
dispatched, `fork_for_row` did not — so the same verb froze the dashboard through the queued path
and not the immediate one. Both now share one gate per far session.

**Consequence.** `delegate_for_id` keeps exactly one caller: `--answer`/`--stop`, whose far reply is
read back. A later change that converts it must move that read, not just the call.
`a_queued_fork_never_follows_the_selection_onto_another_machine` asserts a NEGATIVE, so it drains
first — without that, a dispatched fork's "sending to…" status would satisfy it on the wrong
evidence. → `docs/review-backlog.md`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

