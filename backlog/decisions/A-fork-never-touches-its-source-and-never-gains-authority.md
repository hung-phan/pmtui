---
id: decision-407
title: A fork never touches its source and never gains authority
date: '2027-01-02T12:03:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Forking a streaming or attached session captures a half-written response and can let a fork alter live work.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A fork is an ordinary Standard child in the same project: the source row, terminal, durable content and history are unmodified, and no git branch or worktree is created. It is refused when the source has no known conversation identity, or when a live pane is attached or still changing across two captures under the input lock.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

