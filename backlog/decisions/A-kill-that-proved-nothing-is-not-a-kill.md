---
id: decision-360
title: A kill that proved nothing is not a kill
date: '2027-01-02T12:02:46Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A kill that reached no server returned success, so removal dropped the row and deleted the checkout while the pane kept running.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Terminating reports Confirmed, AlreadyGone or Unconfirmed, and an unconfirmed or silent outcome keeps the row, the checkout and the state. Automatic retirement never kills, a human removal refuses before any kill or prune when the terminal cannot be attested and names the losses it would cause, and a forget verb drops only the registry row, says what it kept and refuses while a live pane of that name exists.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

