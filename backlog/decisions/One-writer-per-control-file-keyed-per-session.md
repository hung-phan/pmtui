---
id: decision-395
title: One writer per control file, keyed per session
date: '2027-01-02T12:03:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Two writers on one state file let a worker claim a transition the harness should have verified.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Each control file has exactly one writer: pmd the ledger, the worker its own artifacts and marker, pmtui only human-owned files such as config.json; sessions sharing a folder keep separate state and leases under a per-session subtree, and dashboard drafts stay in memory. Append-only side logs are written after the state write and a failure there is logged and swallowed.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

