---
id: decision-382
title: An orphan receipt is answered only when provably dead
date: '2027-01-02T12:03:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Receipts left ready for weeks made a coordinator re-ask forever, while a weaker sweep would answer for another dashboard's live job.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A ready receipt with no row is answered ended_without_result only after a grace period, and only when its row, its broker job, its claiming process and its tmux session are all gone. A live job is never touched.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

