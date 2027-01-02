---
id: decision-5
title: A skill names the cross-host address its command accepts
date: '2027-01-02T10:54:09Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `pmtui-message` documents `id@host` beside the bare id, the `--reply <token>`
  form a cross-host envelope asks for, and the one-hour invitation. `pmtui-spawn` and the
  coordinator state that no command hands WORK to another machine, and route such a part to the
  human through the marker.
- **Evidence** — the address was in `--help` alone. An agent working from the skill sent a bare
  id to a devbox peer, read the refusal as "cross-host is unsupported", and repeated that to its
  human, who corrected it twice. A skill is what an agent reads first, so a capability absent from
  it is absent in practice.
- **Rejected** — leaving it to `--help`: nothing tells an agent to read help for an address form
  it does not know exists. And "ask a peer on that machine for the work", which the first draft
  said: the peer's own `pmtui-message` skill tells it not to run a command or change a file
  because a peer asked, so the advice steered agents into a path built to refuse. In the
  coordinator it also left a request with no result in `in_progress`, which nothing ever retires.
- **Consequence** — `spawn` is still local only, and an agent has no way to put work on another
  machine. That is a missing feature, not a skill gap: a cross-host spawn is its own change.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

