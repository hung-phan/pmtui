---
id: decision-373
title: A far reply reaches a pane only through an invitation
date: '2027-01-02T12:02:59Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Any local agent can plant an outbox file with echo, and acking before delivery loses a reply that a refused gate would have retried.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A collected reply is typed into a pane only while this dashboard holds an open invitation matching its token, nonce, peer and host, and the replier is named from that invitation rather than from the file's own from field. Any other reply is acked without delivery, and the ack is sent only after the text is in the pane.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

