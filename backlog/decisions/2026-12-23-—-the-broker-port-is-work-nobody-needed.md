---
id: decision-253
title: 2026-12-23 — the broker port is work nobody needed
date: '2027-01-02T10:58:49Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** The headless-dispatch row is DROPPED, not deferred. The owner answered the product
question directly: "I do not need spawn work to run with no dashboard open."

**Evidence.** The row was confirmed, and stays confirmed — two staged requests sat unclaimed until a
dashboard started. What was never settled is the question
`docs/superpowers/specs/2026-12-21-broker-host-port.md` raises before any code: whether pmd stays
incumbent once it takes the broker, yields to a returning dashboard, or brokers only on opt-in, and
what authority it has to run staged work with nobody watching. An agent sized the port and refused
to start it on that ground: the broker is ~1,900 lines reaching its host through about 45 `App`
call sites, `take_broker_role` holds its flock for the process's life (`spawning.rs:729-769`), so a
headless pmd taking it leaves a dashboard the human reopens unable to reclaim it, and
`lease::spawn_broker_lock_path` is keyed on the registry path alone (`src/lease.rs:128-137`), so pmd
taking that lease inherits the two-dashboards-one-registry bug class as well.

**Why dropping beats building.** None of that is a reason the work is hard to do correctly; it is a
reason the work is large. The decisive fact is that it serves a need the owner does not have. The
honesty half already shipped (2026-12-20): `spawn --status` reports a receipt-less request as
`unclaimed` rather than answering `children: []`, so the gap is VISIBLE rather than silent, and a
person who stages work with no dashboard open can see that nothing claimed it. That is the part
worth keeping, and it is already kept.

**Rejected.** Picking a broker model myself. Three defensible models existed and the spec says to
settle the choice first; choosing one to avoid asking would have committed the product to unattended
behaviour on my own authority. Also rejected: a remote dashboard driving the far broker over ssh,
which would make a second writer of a registry the laptop does not own.

**Do not re-derive.** The row now sits under "dropped by the owner" in `docs/review-backlog.md`.
Reopen it only if the owner asks for unattended dispatch.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

