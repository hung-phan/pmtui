---
id: decision-377
title: Repeat suppression needs a decision fingerprint
date: '2027-01-02T12:03:03Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Matching on question text alone hid a new privileged publish behind an answered ordinary one.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A stale report's decision is dropped only when a stored record identifies that same decision and shows it answered, with the identity computed from the worker's draft before routing. A record with no identity suppresses nothing.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

