---
id: decision-370
title: A peer's version is read from a contract field
date: '2027-01-02T12:02:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
An old host and a mistyped command both exit 2, and matching error text once told a whole machine its network was down.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Every session result document carries its command name on every exit, including usage errors, and a caller decides a host is too old only from that field, never from error wording or an exit code. A new field is optional with a default on the wire struct, and an unknown field is refused with a message saying this build is older than the state it read.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

