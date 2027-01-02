---
id: decision-383
title: Exit codes follow the outcome, not the call
date: '2027-01-02T12:03:09Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A restart hard-coded success after a failed relaunch, so a script read a dead agent as a successful restart.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Exit 0 means an agent is running or the change is done, 3 means ask again with the same arguments and nothing written, 1 means a retry will not help, and 2 is a usage error. A failed teardown or relaunch is never 0, and --json prints a document on any exit that the caller reads instead of the code alone.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

