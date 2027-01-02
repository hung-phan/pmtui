---
id: decision-358
title: Absence is proven by a positive answer, never by silence
date: '2027-01-02T12:02:44Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A moved socket, a timed-out poll and an unparseable receipt were each read as absence, and the code then deleted a live job's checkout, blanked a live host's rows and overwrote a parent's answer.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A pane, session, process, receipt or host counts as gone only on a positive answer from something that could have said otherwise: a NotFound on a stat, a server that answered and lacks the session, or a zero-exit listing for that exact target. Any error, timeout, blank capture, unreadable or oversized file, or unreachable socket means unknown: it keeps the prior state, holds the work and is never overwritten.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

