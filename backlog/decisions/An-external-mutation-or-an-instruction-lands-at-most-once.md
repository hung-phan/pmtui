---
id: decision-402
title: An external mutation or an instruction lands at most once
date: '2027-01-02T12:03:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A crash or retry between a call and its record repeats a push, a child, or the user's original instruction.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Every external mutation persists a pending operation key before the network call and reconciles before any retry, and a request file is published without clobbering so a replayed id is a conflict rather than a second child. An initial Message is submitted only on the fresh interactive launch and is never resent — not on restart, not on resume, and not after an ambiguous launch outcome.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

