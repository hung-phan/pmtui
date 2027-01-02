---
id: decision-227
title: 2026-12-23 — a discard that proved nothing keeps the row
date: '2027-01-02T10:58:17Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `fork_core::discard` refuses on `Killed::Unconfirmed` as well as on `Err`, with a
distinct message for each.

**Evidence, and it is the function's OWN stated contract.** `discard`'s doc says a terminal that
cannot be stopped keeps its row, "because removing the row would hide a live process". An
`Unconfirmed` kill is precisely that case wearing an `Ok`: nothing answered at that address, so the
forked child may still be running — and acting on it removed BOTH the staged row and the state
directory the fork reserved, hiding the live process exactly as the contract forbids. The guard and
its message shape come straight from the `Err` arm that was already there.

Mutation: disabling the settled check fails `a_fork_whose_kill_proved_nothing_keeps_its_disabled_row`,
which asserts the row stays disabled, the reserved state directory survives, and the status names
which of the two refusals it was.

**THIS ENTRY CORRECTS A FALSE CLAIM IN "an abort that proved nothing records nothing" (2026-12-22),
and in PR #226.** That entry said `fork_core.rs:523` "is not a file in this repository", and narrowed
the backlog row from ten call sites to five on that basis. The claim was wrong: the file is
`src/bin/pmtui/fork_core.rs`, and the check that produced the claim looked for
`src/bin/pmtui/app/fork_core.rs` — a path the row never gave. The site is real, it is destructive, and
of everything that row named it has the clearest cost story after `abort`. The narrowing to five
stands for the rest; the count was six.

**The lesson the next agent should take.** A "that file does not exist" result is only as good as the
path it was given, and a wrong path answers the same way a retired file does. Check with a NAME
search before concluding a call site is stale: `grep -rn "fork_core" src` would have found it
immediately, and an `ls` of a guessed directory did not.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

