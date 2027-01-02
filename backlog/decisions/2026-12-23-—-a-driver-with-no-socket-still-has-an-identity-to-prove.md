---
id: decision-262
title: 2026-12-23 — a driver with no socket still has an identity to prove
date: '2027-01-02T10:59:01Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `reach_for_removal` no longer returns early when `driver.socket()` is `None`. Only the
socket COMPARISON is skipped; the identity attestation and the bound kill still run.

**Evidence.** The early return handed back `Reach::EndIt { bound: None }` — an UNBOUND kill — for a
row that records an incarnation perfectly well, on the reasoning that "a driver that reports no
socket cannot disagree with anything". It cannot disagree about WHICH SOCKET. It can still be handed
a replacement server, which is the substitution the binding exists to catch. Found by `pmtui-codex`.

**Why fix something unreachable.** `session_cli.rs` always builds the driver `with_socket`, so no
caller in the tree hits this today, and the finding was filed as a driver-contract hole rather than a
live bug. "Unreachable today" is exactly the kind of claim that rots: the guard would vanish
silently the first time a destructive path met a driver without a socket, and nothing would fail.
Comparing sockets and proving an incarnation are different questions, and only the first needs
`ours`, so separating them costs one `Option` and a guard clause.

**AND THE FIRST VERSION LEFT HALF THE HOLE.** `pmtui-codex` re-reviewed it: the attestation does now
run for a socket-less driver whose row records an identity, but with NEITHER a socket NOR a
`launch.server`, a row that NAMES an endpoint still got an unbound kill having passed no check at
all — not the address comparison, which needs `ours`, and not an identity proof, which needs a
record. That case now refuses. A chat child records no identity by design, which is why the rule is
not unconditional: its removal still compares addresses, because the real CLI always knows its own
socket.

**Rejected.** Making a socket-less driver unrepresentable for destructive paths. A larger change to
the trait for the same guarantee, and `Driver::socket` returning `Option` is load-bearing elsewhere.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

