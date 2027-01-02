---
id: decision-364
title: A scheduled time keeps the offset it was typed in
date: '2027-01-02T12:02:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A stored instant slides by an hour across a DST change, which a daily task must not do.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A wall-clock schedule is stored with its zone offset and converted to an instant only on demand, and an entry with no offset uses the owning machine's zone.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

