---
id: decision-357
title: A guarded verb compares a row instance, not its address
date: '2027-01-02T12:02:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A recreated row with the same id and root was killed by a confirmation opened against the row it replaced.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A removal or message verb captures an opaque instance id when its confirmation or composer opens, and compares it before any kill, receipt or keystroke. Matching id, root or session name is not enough, because none of them tells a replacement from the original.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

