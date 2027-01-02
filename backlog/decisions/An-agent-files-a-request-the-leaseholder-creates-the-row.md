---
id: decision-404
title: An agent files a request; the leaseholder creates the row
date: '2027-01-02T12:03:31Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A second creator races the broker, and an agent-named directory or an unbounded tree puts session state wherever the agent asks.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
An agent asks for a session only by writing a request file under its own state directory, and only the process holding the registry-keyed broker flock turns a request into a row — the command never reads or writes the registry and never calls tmux. A child is one level deep (a spawned session cannot spawn, and a fork copies spawned_by) and its directory must already exist inside the parent's canonical root.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

