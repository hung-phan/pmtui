---
id: decision-410
title: A park is not a state on a row nobody drives
date: '2027-01-02T12:06:40Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
monitoring means the agent asked the harness to wake it, and pmd_drives_row is false for a Standard row, so the nap never ends. Measured on the fleet: a session flipped to Standard at 1797399662 had a marker written 1797663140, three days later, still asking for a wake in 3600s.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
On a Standard row with no open stops, a marker reporting monitoring or working no longer sets the posture: the row reads idle. Only a blocked marker still raises needs-you, and a marker that cannot be read keeps the posture — absence means a NotFound from symlink_metadata and nothing else.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

## Alternatives

<!-- SECTION:ALTERNATIVES:BEGIN -->
Keeping the agent's own monitoring because the worker wrote it and still runs was tried first. It cannot be told apart from a park left over before the flip, and neither one will be woken. The agent's account is not lost either way: the preview's current line shows the marker's own status text.
<!-- SECTION:ALTERNATIVES:END -->

