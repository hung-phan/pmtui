---
id: decision-173
title: 2026-12-18 — a far child names its parent by label
date: '2027-01-02T10:57:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `remote_view_in` resolves a far child's `spawned from` label from the parent's
  `name` in the SAME host's listing, normalized again on this side, falling back to the id: the
  local rule in `refresh.rs`. Answers the Limit bullet of "a far host's child jobs are read through
  `session --jobs`", earlier.
- **Why** — the label is display only (board and preview head); lineage, `RowKey` and every lookup
  still use `spawned_by`, the id. Re-normalizing costs nothing and keeps a far host that sends an
  empty or rejected name from drawing "from " with nothing after it.
- **Rejected** — resolving across hosts: a parent is on its child's host, and a label from one host
  must never answer for another host's id.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

