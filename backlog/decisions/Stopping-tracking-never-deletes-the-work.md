---
id: decision-406
title: Stopping tracking never deletes the work
date: '2027-01-02T12:03:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Deleting a row pruned a checkout holding real work and hid a process that was still running.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A failed launch removes only the staged row and state directory it reserved, and a row whose terminal could not be stopped stays so the live process remains visible. Forgetting a child keeps its row, worktree, branch, log and state, and no later writer may stamp over a forgotten receipt.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

