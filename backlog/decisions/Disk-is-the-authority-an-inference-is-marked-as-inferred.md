---
id: decision-394
title: Disk is the authority; an inference is marked as inferred
date: '2027-01-02T12:03:21Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A driver that trusts memory or pane scraping double-drives work after a crash and shows a confident glyph over a guess.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
The driver treats memory as a cache and rebuilds the world from .project-state/ on restart, and every control decision reads a state file rather than scraped pane text. Where only the pane can be read, the mark says so — a tilde, not the working glyph the agent reports.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

