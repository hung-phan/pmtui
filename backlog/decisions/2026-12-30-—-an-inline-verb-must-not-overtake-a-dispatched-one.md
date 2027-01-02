---
id: decision-298
title: 2026-12-30 — an inline verb must not overtake a dispatched one
date: '2027-01-02T10:59:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** the in-flight gate is per far SESSION — `(ssh, registry, id)` under `kind: "session"` —
and the INLINE path asks it too (`App::session_write_in_flight`). A converted verb keeps
`kind: "session"`; `kind` tells the DRAIN which tail to run and nothing more.

**Evidence:** `pmtui-codex` held a dispatched `--directive`, pressed `f`, and recorded the wire order
from the ssh argv log as `--fork` THEN `--directive`. `fork_core` reads the CURRENT directive and
gives it to the child, which keeps it permanently — so the child inherited the instruction the human
had just replaced. Before any verb dispatched, the keypress order WAS the wire order and nothing
could overtake anything, so the dispatch created this.

**Alternative rejected:** a gate per verb family. It is what `kind` in the key invites, and it reopens
exactly this: a dispatched `--directive` and an inline `--fork` would hold different keys and neither
would see the other. `pmtui-codex` named that trap explicitly when reporting the defect.

**Consequence:** the four verbs still inline — `remove`, `restart`, `fork`, and the goal-then-tier
pair — are now REFUSED while a dispatched verb is out for that row, rather than silently reordered.
That is a visible behaviour change and the right one: "already sending a change to X on Y. This one
was not sent" is a sentence a person can act on.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

