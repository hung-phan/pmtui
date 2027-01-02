---
id: decision-385
title: A conversation id is created once, and the engine reports it
date: '2027-01-02T12:03:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A second start over a live pane wrote a fresh conversation id the running agent never had, and an unanchored title match let an agent that quoted the prompt write a foreign id over the session identity.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A persistent session creates its conversation only once and resumes on every relaunch, never creating on a known id or over a live pane, and pause and resume share one implementation that leaves a live agent alone. Codex reports its id through the notify hook, and the title-generation turn is dropped by a match anchored at both ends of codex's template.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

