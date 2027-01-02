---
id: decision-359
title: A destructive step acts only on the attested server
date: '2027-01-02T12:02:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A replacement server at the same socket path reported the child absent, and the broker pruned the row and worktree while the original pane still had a viewer attached.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A row records the tmux server its launch ran on, as pid and start time, and a kill or prune runs as one connection that checks that identity and holds the mutation in the true branch, requiring exit 0 and the positive marker together. A socket path, a session name or a pid is an address and never an identity, a row records no identity it did not issue, and the identity and name are validated before they enter a tmux command string.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

