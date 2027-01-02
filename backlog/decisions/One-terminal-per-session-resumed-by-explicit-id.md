---
id: decision-399
title: One terminal per session, resumed by explicit id
date: '2027-01-02T12:03:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Relaunching on a mode switch loses the conversation, and --continue picks the wrong one when several sessions share a folder.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Each session owns exactly one tmux terminal named pm-<id>-<hash>, launched once under driver.lock by whichever of pmtui or pmd needs it first, and every wake resumes its conversation by explicit id — never --continue and never a fork. A Standard-to-Autopilot switch changes only whether pmd nudges; it never kills or relaunches the terminal.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

