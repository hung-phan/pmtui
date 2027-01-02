---
id: decision-400
title: Launch-time posture and trust outlive a mode switch
date: '2027-01-02T12:03:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Auto-answering a prompt the human was meant to see runs the agent in a tree, or with permissions, nobody approved.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A terminal launched interactive keeps interactive approvals after a flip to Autopilot, and no launch path writes a codex trust profile or pre-trusts a directory. An autopilot session facing an unanswered approval or trust screen parks and surfaces as needs-you; only an explicit restart relaunches it unattended.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

