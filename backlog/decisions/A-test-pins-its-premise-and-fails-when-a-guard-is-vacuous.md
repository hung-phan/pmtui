---
id: decision-391
title: A test pins its premise and fails when a guard is vacuous
date: '2027-01-02T12:03:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Three probe tests passed on the machine that had the binary and failed in CI, and a path-component test passed against vulnerable code because another check refused its inputs.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A test pins the answer it depends on, such as a decider verdict, a binary on PATH, or colours read from a loaded theme rather than the process-wide one, so it gives the same result on any machine. A premise that cannot hold skips with a named reason instead of being weakened, a guard test uses an input only that guard can refuse, and a loop whose body never runs fails.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

