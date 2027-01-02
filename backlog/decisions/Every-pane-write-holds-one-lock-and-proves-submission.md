---
id: decision-384
title: Every pane write holds one lock and proves submission
date: '2027-01-02T12:03:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Claude submits on one Enter and codex needs a second, so a retryable failure would loop forever with the bytes still in the box.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A pane write holds input.lock from the final recheck through the paste and the Enter. On codex only, a second Enter and a read-back prove submission, and a failed proof exits 1 rather than a retryable 3.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

