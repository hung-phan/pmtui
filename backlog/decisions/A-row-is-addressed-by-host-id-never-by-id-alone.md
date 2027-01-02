---
id: decision-356
title: A row is addressed by (host, id), never by id alone
date: '2027-01-02T12:02:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Two machines can hold the same session id, so an id-only lookup sends a delete, rename or send to the wrong machine and purges its state.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
Every selection, click, overlay, cache key, draft, prompt and notification names a row by host and id together, and a prompt uses the host captured when it opened rather than a re-read of the selection. A host label that matches two configured hosts refuses the verb instead of picking the first.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

