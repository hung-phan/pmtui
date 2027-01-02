---
id: decision-387
title: State is carried by shape or weight, not by hue alone
date: '2027-01-02T12:03:14Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Across 39 themes most hue roles fell to between 1.0 and 1.8:1 as text, so a switched-off session was indistinguishable from a quiet one.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A state, chip or header uses a hue only where a measured theme role clears 3.0:1 against both the page and the selection band on every theme, and otherwise uses the ordinary ink with weight or shape; colours come from a ROLE in src/theme.rs, never from a render site. A paused row draws its own glyph, sorts below live rows in its machine, and never counts as needing a human.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

