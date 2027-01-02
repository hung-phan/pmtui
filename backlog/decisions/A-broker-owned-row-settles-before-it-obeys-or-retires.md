---
id: decision-405
title: A broker-owned row settles before it obeys or retires
date: '2027-01-02T12:03:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Acting on a half-made row races the broker, and a swept-away failure or a timed-out long run is work nobody ever sees.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A pending or attempted row that is still disabled refuses Enter, restart, mode, message, pause and fork, and a job row refuses every lifecycle key but attach and clear. A row retires only on done or cancelled, never while a human is attached or a process is live and never on a dashboard clock, so needs_human, failed and ended_without_result stay visible until a human clears them.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

