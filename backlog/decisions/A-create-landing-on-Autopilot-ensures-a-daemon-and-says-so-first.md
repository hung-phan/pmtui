---
id: decision-58
title: A create landing on Autopilot ensures a daemon, and says so first
date: '2027-01-02T10:55:04Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `src/bin/pmtui/app/create.rs:317` gates the daemon on the mode AND the tier,
  and the status message leads with the daemon clause.
- **Evidence** — a Standard agent-loop row is undriven BY DESIGN (`pmd_drives_row`), so starting
  a daemon there contradicts the copy telling the human they drive it. `keybar_line` truncates a
  transient status to a third of the bar, so a trailing daemon fragment is the part that is lost.
- **Rejected** — ensuring a daemon on any create.
- **Consequence** — only Autopilot starts a daemon.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

