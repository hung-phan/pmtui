---
id: decision-300
title: >-
  2026-12-31 — the last two convertible verbs, and the fallback the dispatcher
  never had
date: '2027-01-02T10:59:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `--restart` and `--fork` dispatch through `dispatch_for_id`. Both callers only ask
`is_remote()`, so neither needed new plumbing — but the per-session gate matters more for these two
than for a reporting verb: a repeated `--restart` can stop the REPLACEMENT the first one started, and
a fork is not idempotent at all, because `fork_core` reserves a fresh id per call.

**Evidence, found by converting:** `dispatch_session_verb` called `run_delegated_write` DIRECTLY and
so had no `--start-pmd` compatibility retry. Every verb moved off the render thread before this had
silently lost it; nothing noticed because none of those four carries the flag. `--restart --start-pmd`
does, and its existing test — which asserts TWO invocations, the second without the flag — failed the
moment it dispatched. Both the dispatcher and the goal worker now go through
`run_verb_with_start_pmd_fallback`, and the skew suffix travels with the receipt as it does inline.

**A `Refused` arm in `restart_agent` was DEAD CODE, and a mutation proved it.** `Delegation::is_remote`
is true for a refusal — which is the whole reason it exists, so that a refused remote row cannot fall
through to the local path where `r` would find this registry's namesake and restart THAT. Removing the
arm changed nothing, so it is gone; the guarantee it was trying to express is pinned instead by
`a_refused_remote_restart_does_not_restart_a_local_namesake`, which asserts the local path was never
entered.

**Consequence:** ten of the eleven delegated call sites now dispatch. `remove` is the last, and it is
BLOCKED rather than pending — see `docs/review-backlog.md`: it may go off-thread only once the wire
carries the identity the human confirmed and the far side checks it before the kill.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

