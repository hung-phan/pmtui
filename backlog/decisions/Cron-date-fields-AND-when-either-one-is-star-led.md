---
id: decision-362
title: Cron date fields AND when either one is star-led
date: '2027-01-02T12:02:48Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Treating */2 as restricted OR'd it with every weekday, so the task fired every day.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Day-of-month and day-of-week follow Vixie's rule: a star-led field lets the other decide by AND, and only two restricted fields OR. A stepped star counts as unrestricted, and a parsed expression displays its own source text.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

