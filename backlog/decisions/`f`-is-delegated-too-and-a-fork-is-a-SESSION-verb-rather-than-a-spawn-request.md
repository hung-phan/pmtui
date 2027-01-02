---
id: decision-25
title: '`f` is delegated too, and a fork is a SESSION verb rather than a spawn request'
date: '2027-01-02T10:54:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `pmtui session --fork` branches a session's conversation into a new Standard
  session ON THAT HOST, and the dashboard's `f` on a remote row is delegated to it.
  `src/bin/pmtui/fork_core.rs` is the one implementation, shared with the dashboard's own `f`. The
  view-level refusal still runs LOCALLY first, for either machine. The outcome line names the
  child, because the id is the point of the verb and the caller cannot see the row.
- **Evidence** — the alternative was the spawn surface (`pmtui spawn`), which is where sessions are
  normally created. It is the wrong one: a spawn request is claimed by the dashboard's spawn
  BROKER, so a fork through it would need a dashboard running on the far host, while
  `pmtui session --fork` does the work itself. A fork is also an action ON an existing session —
  it reads that session's live pane under that session's input lock — which is exactly what the
  session surface is for. The refusal `f` used to give ("needs the spawn broker there") named a
  dependency the delegated form does not have.
- **Rejected** — forking locally from a remote source's conversation id. A fork must read the
  SOURCE'S LIVE PANE (a Standard codex session's only record of its rollout is its own process),
  hold that session's `input.lock` for the whole wait, and launch the child beside it. None of
  that is possible from another machine.
- **Consequence** — `fork_core::fork` returns a typed `ForkRefusal` whose `retryable` flag is the
  CLI's 3-vs-1 split: a contended input lock, an attached human and a source still mid-turn are
  ask-again; a missing conversation, a ledger/registry disagreement and an unprovable child
  identity are not. `tests/integration/session_fork.rs` holds the whole contract against real
  tmux, and fails when the child's row is published with the source's conversation id instead of
  its own. `f` leaves the refusal lists; only `v` remains.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

