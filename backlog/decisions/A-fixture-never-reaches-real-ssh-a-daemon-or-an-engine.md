---
id: decision-390
title: A fixture never reaches real ssh, a daemon or an engine
date: '2027-01-02T12:03:17Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
zsh sources ~/.zshenv on every -c invocation, so a real engine ran in the pane and a live model's verdict made the failure differ on each run.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Fixtures use a stub ssh, a file sentinel and no real pmd, notifier or LAN address, they never hand-write a wire value the real host cannot emit, and a stub binary is created through the shared rename-and-copy helper. A stub put on PATH also sets SHELL=/bin/sh on whatever creates the tmux server, and a fixture sweeps tmux servers whose owning pid is dead, because a killed run cannot clean up in Drop.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

