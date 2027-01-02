---
id: decision-374
title: A reply token id is one path component
date: '2027-01-02T12:03:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Path::join with an absolute token discarded the directory, so a far agent could create or delete arbitrary files.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A token id is parsed as a single path component with no separators, dots or control bytes, in the one parser both --reply and --ack use, and the ack compares token text inside each outbox file instead of joining the token into a path.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

