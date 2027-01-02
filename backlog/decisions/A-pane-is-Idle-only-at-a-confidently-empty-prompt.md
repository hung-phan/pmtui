---
id: decision-379
title: A pane is Idle only at a confidently empty prompt
date: '2027-01-02T12:03:05Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Reading logo art as idle stalled a first nudge forever, and a failed capture read as proof reported codex sends as submitted when they never went.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A pane reads Busy unless its capture shows a confidently empty prompt, and idle needs two byte-stable captures. A blank or failed capture is unknown and proves nothing about working, dead, idle or submitted.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

