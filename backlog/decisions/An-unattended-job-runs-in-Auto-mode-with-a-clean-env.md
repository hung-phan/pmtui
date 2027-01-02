---
id: decision-386
title: An unattended job runs in Auto mode with a clean env
date: '2027-01-02T12:03:13Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Under acceptEdits every Bash call was denied so a job reported failure having run nothing, and an inherited env published spawn requests as the dashboard.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A job runs in Auto permission mode with the managed-session PMTUI variables unset.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

