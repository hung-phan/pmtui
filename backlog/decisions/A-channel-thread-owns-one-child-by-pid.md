---
id: decision-83
title: A channel thread owns one child, by pid
date: '2027-01-02T10:55:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `serve_channel` refuses to store into an occupied slot, and its tail takes the
  child back only when the slot still holds the pid it stored.
- **Why** — `end_serve_channel` kills the child and clears the guard but does NOT wait for the
  channel thread, so an orphan can still be between its last line and its tail when the next poll
  starts a channel. The unconditional `slot.take()` then killed the NEW channel's child, and the
  mirror case — the orphan clearing the guard while a live channel held the slot — let the next
  start OVERWRITE a live handle, dropping a `Child` nobody killed or reaped. Neither loses a reply
  (the poll is the fallback and the far outbox is durable), but one costs an interval of latency
  and the other leaves a zombie per occurrence.
- **Found by review.** Pinned by `a_second_channel_refuses_to_overwrite_the_slot`, checked by
  reverting the guard. What is NOT pinned, and says so in the test: that the tail KILLS and WAITS
  rather than merely dropping the handle — a bare `take()` passes every test here.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

