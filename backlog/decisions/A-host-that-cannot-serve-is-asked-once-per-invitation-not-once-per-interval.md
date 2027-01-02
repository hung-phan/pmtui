---
id: decision-84
title: A host that cannot serve is asked once per invitation, not once per interval
date: '2027-01-02T10:55:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `serve_channel` returns whether the host is worth asking again, and
  `start_serve_channel` clears the per-host `channel` guard only when it is. A far side that
  REFUSED keeps the guard SET, so no later poll restarts it; `tend_serve_channel`'s
  not-collecting arm frees it when the invitation closes. The discriminator is the one
  `RemoteFleet::pane_gone` already uses: a greeting means it speaks the protocol, otherwise 255 or
  a signal is ssh failing to get there and any other code is the far side refusing.
- **Why** — `collect` is FLEET-WIDE (`set_collecting(!invites.is_empty())`) and `INVITE_TTL_S` is
  3600, so one cross-host message opened a channel against EVERY configured host for an hour. A
  host whose pmtui predates `serve` answers its usage error in milliseconds, the thread ends, the
  guard clears, and the next poll tries again — about 1800 ssh execs per host per invitation, with
  `stderr` discarded and nothing recorded, so entirely invisible. The comment claiming a dropped
  connection is "reconnected rather than hammered" was true only of a far side that had greeted.
- **Why no per-host state** — the latch IS the existing guard, left set. Resetting it when the
  invitation closes costs one probe per conversation, which is the right price for noticing that a
  host has been upgraded.
- **Found by review.** Pinned by `a_far_side_that_refuses_latches_off_but_an_unreachable_one_does
  _not` (exits 2, 127 and 255) and `starting_a_channel_keeps_the_guard_for_a_host_that_refused`,
  checked by reverting the latch.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

