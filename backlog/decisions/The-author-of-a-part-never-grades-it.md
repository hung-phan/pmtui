---
id: decision-381
title: The author of a part never grades it
date: '2027-01-02T12:03:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
The author's only signal is a receipt saying its own run succeeded, which is not an independent check.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
When a part's result matters, a second job that wrote none of the work checks it and reports a verdict bound to the reviewed commit at dispatch. The author's part stays open until that verdict is read.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

