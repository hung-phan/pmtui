---
id: decision-228
title: 2026-12-23 — a reaped count means a kill this process made
date: '2027-01-02T10:58:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `reap_owned_sessions` and `sweep_orphan_loops` count only `Killed::Confirmed`.
`Unconfirmed`, `AlreadyGone` and `Err` are all excluded. The log wording does not change, because
counting `Confirmed` is what makes "reaped" and "swept" true.

**Evidence, and it corrects my own reasoning.** Both filtered on `terminate(…).is_ok()`, and
`Unconfirmed` is an `Ok`, so `pmd: signal received — reaped N owned session(s)` and
`pmd: startup reaped N stale supervisor session(s)` could claim sessions nothing killed. I recorded
this as not worth fixing, on the grounds that the sessions came from `list_sessions()` on the same
driver moments earlier. `pmtui-codex` refuted that on 2026-12-23: listing moments earlier proves only
that the pane existed THEN. It asked for the metric to be fixed and the control flow left alone,
which is what this does — both reapers still ATTEMPT every session they own, and no late cleanup
retry was added.

**`AlreadyGone` is excluded too, and that is the half a `kill_is_settled` filter gets wrong.** A
server answering `can't find session` means something ENDED that session; it does not mean this call
did. `pmtui-codex` offered counting settled with a relabelled line as the alternative; counting
`Confirmed` keeps the existing wording honest, so the wording stayed.

Two mutations. Restoring `.is_ok()` fails `a_kill_that_proved_nothing_is_not_counted_as_reaped`.
Counting `kill_is_settled` instead ALSO fails it — but only after the test grew a second case: the
first version scripted a kill that reaches no server, which both predicates exclude, so the settled
mutation survived unnoticed. A TEST FOR AN EXCLUSION MUST EXERCISE EACH THING EXCLUDED.

**What this does not do.** An outcome filter cannot stop a kill landing on a SUBSTITUTED server. That
is the identity-binding work, and `pmtui-codex` named the distinction when it asked for this.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

