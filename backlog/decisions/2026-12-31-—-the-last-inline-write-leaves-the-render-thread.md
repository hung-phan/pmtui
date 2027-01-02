---
id: decision-317
title: 2026-12-31 — the last inline write leaves the render thread
date: '2027-01-02T11:00:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen.** `--answer`/`--stop` dispatches, and the inline write path is DELETED:
`delegate_for_id`, `send_session_verb`, `session_write_in_flight` and `Delegation::Sent` are gone.
Every far write now goes out through `dispatch_session_verb` and comes back through the drain.

**Evidence.** The backlog called this one the hard conversion, because its far reply "is READ BACK".
That was wrong, and reading the code is what showed it: the remote arm of `submit_answer`
(`app/prompts.rs`) IGNORES the `Delegation` it gets. The overlay is already closed — `submit_answer`
sets the mode before the write goes out — and the answer is resolved LOCALLY against the options the
listing carried, because a remote row has no local registry entry or ledger to read. So nothing
local ever depended on the far reply, and the conversion is a one-line swap.

The inline twin also carried the same defect as the create did: `send_session_verb` ran
`run.map_err(|e| e.why)`, discarding `Unreached::after_spawn`, so an answer whose reply was lost
AFTER the far command ran was reported as "could not reach". The dispatched worker already splits
those three cases, so converting fixed it rather than porting it.

`session_write_in_flight` existed only to give the inline path the same gate the dispatching path
takes from `map.contains_key`. With no inline path it has no callers, and `Delegation::Sent` had no
producer — `remove_project`'s arm for it had been vestigial since the draft decision moved to the
drain.

**Alternative rejected.** Keeping `delegate_for_id` for a future caller. `AGENTS.md` says not to
retain branches for removed modes, and a second way to write to a far host is exactly what
"an inline verb must not overtake a dispatched one" was written about: the gate only works because
there is one door.

**Consequence.** Three test assertions that read `!status.starts_with(DELEGATED)` had gone VACUOUS,
because every verb now answers the host-named form, which does not start with the row-only one. Two
became `nothing_in_flight(&app)` — the durable fact, which no wording change can hollow out — and
the third asserts its own sentence by content, because the goal-save worker composes
`"alpha: goal saved on devbox"` rather than the shared receipt.

A probe worth recording: mutating the answer to read the SELECTION rather than the stop's row passes
every test, and that is correct rather than a gap. `answering_stop()` finds the stop ON the selected
view, so `found` is one atomic read of id, host, mode and stop; a drifted selection fails the stop
lookup instead. The residual case — a namesake holding a stop of the same id, which needs the same
epoch second — is named in the comment there and is not closed by this change.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

