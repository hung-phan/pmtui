---
id: decision-28
title: The answers lock sits in agent-writable space, and that is not a new exposure
date: '2027-01-02T10:54:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `answers.json.write.lock` stays beside the file it protects, inside
  `.project-state/sessions/<seg>/`, which is writable by that session's own agent
  (`purge.rs` states this). It is not moved outside, and the lease is not weakened.
- **Evidence** — an agent holding that `flock` would make every human answer to it spend the 2s
  budget and refuse. But `state::read_json_or` propagates a parse error, so the same agent can
  already deny its own answer channel by writing one invalid byte into `answers.json`: the append
  fails before any lock exists. The lock adds a second way to do what was already possible, not a
  new class of exposure. Raised by an independent review, which was right about the mechanism.
- **Rejected** — keying the lock off the registry path to get it out of that directory:
  `append_answer` is given a `ProjectPaths` and nothing else, and threading the registry through
  the state layer to defend against a threat that already has a cheaper route is cost without a
  gain. Also rejected: proceeding unlocked after the budget, which restores the lost update in
  exactly the case the lock exists for.
- **Consequence** — if a session's own agent ever becomes a trust boundary worth defending here,
  the fix is the whole directory, not this one file. `lease::try_acquire` opens with
  `create(true).write(true)` and follows symlinks; nothing is ever written through that handle.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

