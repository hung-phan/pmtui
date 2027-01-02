---
id: decision-372
title: A file another process can write is opened defensively
date: '2027-01-02T12:02:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
One planted FIFO blocked open() before any file-type test could run and wedged the daemon sweep and then the dashboard frame.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Any file written by a worker, a child or another machine's agent is opened non-blocking and no-follow, proved to be a regular file, and size-capped before it is parsed, through the one shared helper every reader uses, the dashboard frame included. A write-time limit is not a control, and a planted file is assumed.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

