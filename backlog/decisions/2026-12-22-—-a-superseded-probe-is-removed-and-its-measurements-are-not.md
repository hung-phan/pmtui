---
id: decision-223
title: 2026-12-22 — a superseded probe is removed, and its measurements are not
date: '2027-01-02T10:58:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `Driver::liveness`, its default, the `Liveness` enum and `TmuxDriver`'s implementation
are deleted. `observe_server` is the only probe a destructive caller may read, and `is_alive`'s doc
now names it instead.

**Evidence.** The backlog row claiming zero production callers was checked rather than trusted: the
only remaining `.liveness(` sites were in `src/tmux/tests/fake.rs`. The row also carried a
precondition for its own fix — remove it only after confirming `observe_server`'s real-tmux test
covers each case the deleted tests prove. It does, in a strictly stronger form: a socket with no
server gives `ServerAnswer::Unasked`, a live server gives `present` either way, and the live-but-EMPTY
server case that disproved the FIRST version of `liveness` is covered because the identity survives
it.

**Two measurements would have died with the code, and both moved instead.** This is the whole point
of the entry.

- `liveness_separates_a_servers_no_from_no_server_at_all` contrasted against `is_alive` to show that
  the exit code ALONE turns silence into "no". `observe_server`'s test made no such comparison. The
  contrast now lives there, both halves of it: a socket with no server, and a live server that looked
  and did not find it, each asserted to be `false` from `is_alive` while `observe_server` separates
  them.
- `the_default_liveness_never_claims_an_absence_it_cannot_prove` pinned that a trait DEFAULT must not
  promote a two-valued `false` into proof. Nothing pinned the same property for `observe_server` —
  checked, not assumed — so deleting that test would have left it untested on the API that replaced
  it. It is now an assertion in `every_optional_probe_defaults_fail_safe`, against `MinimalDriver`,
  which is the test that exists for exactly this invariant.

**Alternative rejected.** Keep the method for its tests, which is what the previous doc said: "kept
for its measured contract and its tests; removing it is a `docs/review-backlog.md` row". Rejected
because the hazard it creates is live rather than hypothetical — the terminate audit named `liveness`
as the cautionary tale while reaching for a probe of exactly its shape. A documented, superseded,
identity-blind API is the next reader's obvious choice. Keeping the measurements without keeping the
code gets both.

**Consequence a later change must respect.** There is now ONE probe for a destructive decision and no
second-best beside it. A future three-valued probe that separates silences without naming SERVERS
would repeat this; the distinction a destructive caller needs is which incarnation answered, not
merely whether anyone did.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

