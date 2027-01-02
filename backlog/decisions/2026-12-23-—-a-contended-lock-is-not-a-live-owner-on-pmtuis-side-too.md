---
id: decision-229
title: 2026-12-23 — a contended lock is not a live owner, on pmtui's side too
date: '2027-01-02T10:58:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `daemonctl::ensure_pmd_with` and `takeover::claim` take the socket-owner and
single-instance locks through `lease::acquire_with_retry` instead of a bare `try_acquire`.

**Evidence.** `flock` is held per OPEN FILE DESCRIPTION, and `docs/decisions.md` already records the
mechanism under "a stub nobody can exec yet is not a failure": `cargo test` — and the dashboard,
which forks a tmux child on practically every frame — forks children that inherit an open descriptor
and keep it until they exec. So a lock that is genuinely free reads as held for microseconds.
`src/lease.rs:215` names this as a deliberate residual race "mitigated on the OTHER side, by
`acquire_with_retry`" — and pmtui was the side that never did.

**THIS WAS A PRODUCTION HAZARD, not only the test flake it was filed as.** `App::ensure_daemon`
passes the REAL `socket_owner_lock_path` into that bare `try_acquire`, so a transient inherited
descriptor made it answer `socket <x> belongs to another registry` and start no daemon at all —
autopilot on, nothing driving. `pmd` already retried on this exact path with the same three attempts
and 50 ms (`bin/pmd.rs:441`); the asymmetry was the bug.

**What the two backlog rows got wrong.** `pmd.rs:744` prescribed a per-process socket suffix; both
locks that test takes are already unique per run, so the rename would have changed nothing — and my
own correction to it stopped one step short, saying a concurrent holder "should not be able to name"
that tempdir path. It does not need to name it; it inherits the descriptor. The `takeover.rs:268`
row prescribed `lsof` on failure, which cannot work: the holder releases at `exec` microseconds
later, so the `lsof` would come back empty every time and read as a refutation.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

