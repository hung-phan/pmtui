---
id: decision-403
title: Admission counts live children after recovering them
date: '2027-01-02T12:03:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A handover at capacity otherwise admits new children beside live ones it has not yet seen.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
MAX_LIVE_CHILDREN counts live and reserved children across every endpoint, recovery of existing launches runs before any new child is admitted, and an uncertain child never counts as a free slot. A row that is no longer tracked but whose session is still live keeps holding its seat.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

