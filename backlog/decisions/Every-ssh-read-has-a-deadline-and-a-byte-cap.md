---
id: decision-369
title: Every ssh read has a deadline and a byte cap
date: '2027-01-02T12:02:55Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
An unbounded read let the far side choose our memory cost, and keepalive set on one form alone was dead, so stuck far sessions stacked until the host locked out every command.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A one-shot ssh read runs with a 30 second deadline and a byte cap, an over-cap answer is an error rather than a shorter answer, and a late read is refused again instead of killed; delegated writes keep no deadline. Every ssh form, the interactive attach included, uses the same multiplexed master options, so keepalive actually applies.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

