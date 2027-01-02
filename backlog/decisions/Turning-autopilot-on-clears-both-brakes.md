---
id: decision-43
title: Turning autopilot on clears both brakes
date: '2027-01-02T10:54:48Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Daemon and job engine" group in `docs/decisions.md`.

- **Decision** — `src/bin/pmtui/edit.rs:226` re-arms the park and clears the awaiting-report
  watermark, so the next sweep drives the row.
- **Evidence** — two independent brakes exist, `Monitoring{until}` and
  `nudged_at_report_generation`. Releasing only the park makes pmd look sooner and then re-park
  for `DEFAULT_STALL_BUSY_S` (1800 s).
- **Rejected** — clearing the watermark on a CADENCE change: a new interval is not permission to
  interrupt work in flight.
- **Consequence** — the two brakes must be cleared together, and only by the autopilot switch.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

