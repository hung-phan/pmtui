---
id: decision-366
title: The broker lease is handed to an asker that still waits
date: '2027-01-02T12:02:52Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A single marker overwritten by a second waiter let a live asker exit 3, and a pid is not an identity.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A holder yields the lease only to a waiter holding a shared flock on the per-registry waiters file, or to a registry-scoped yield request it reads after a refresh, and the asker retries within a bounded window rather than the holder guessing who asked. Pid files, markers and /proc liveness never decide a handover, and a request older than sixty seconds is ignored.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

