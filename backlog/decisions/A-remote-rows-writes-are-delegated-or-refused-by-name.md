---
id: decision-367
title: A remote row's writes are delegated or refused by name
date: '2027-01-02T12:02:53Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A local write to a remote row edited the wrong machine, and a local gate placed above the remote arm refused every remote send.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Only the owning host's pmtui writes that host's state, so every verb with a delegated form goes to that host through one dispatch path with at most one write per far session in flight, and every local gate sits below the remote arm. A verb with no delegated form refuses and names the host, and the far host's own gate decides whether the write is allowed.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

