---
id: decision-355
title: Every registry mutation goes through one locked update
date: '2027-01-02T12:02:41Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Twelve concurrent writers without the lease silently lost two row updates, and a removal that raced a broker mid-harvest killed a staged child at the same id.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
All registry changes go through Registry::update under the write lease, with load, mutate and save inside the lock, and every removal path takes that lease inside the one shared removal function so the dashboard, the CLI and a remote caller are all gated. A contended lock refuses as retryable, and the registry lease is never held while taking the broker lease.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

