---
id: decision-397
title: The decider gate is pure and its context is clamped
date: '2027-01-02T12:03:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Agent-authored text inside the gate, or counted against the budget, makes the sessions with the most history silently lose their consult.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
policy::decide_kind takes only tier and stop kind — no ledger prose, no counters, and nothing transport- or engine-specific — and it runs before any LLM consult. The situation projection is clamped to 2 KiB, fenced as untrusted data, and excluded from the consultable byte budget.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

