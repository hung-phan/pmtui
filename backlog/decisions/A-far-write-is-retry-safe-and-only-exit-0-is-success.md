---
id: decision-368
title: A far write is retry-safe, and only exit 0 is success
date: '2027-01-02T12:02:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A create reserves a fresh id on every call, so a retry after a lost ssh reply made a second session.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A delegated write carries an operation id minted when the form opened plus the value it expects, which the far host compares under its own lease, and a toggle is sent as an absolute enable or disable. Exit 0 is the only success, and a lost reply is reconciled by re-listing and never reported as a plain failure, because the command may have run.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

