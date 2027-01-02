---
id: decision-378
title: The floor reads the whole question as an ASCII marker list
date: '2027-01-02T12:03:04Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A single join either splits a word such as publish or welds two together, and either error can let an automatic approval through a publish gate.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
The hard floor and the decider read the joined multi-row question and take the union of the joined and unjoined reconstructions, matching an ASCII marker list after invisible characters are stripped, with no Unicode normalisation. A miss falls to the read-only decider, which escalates on any failure and never approves.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

