---
id: decision-101
title: A delegated pause writes both switches and ends the agent (2026-12-06)
date: '2027-01-02T10:55:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `session_ops::pause` does all three writes (registry `enabled`, the session's
  `config.autonomy`, the pane) and is the ONE implementation, called by the dashboard's `p` and by
  `pmtui session --pause`. It is idempotent, and reports the two best-effort halves beside the
  registry outcome rather than failing on them.
- **Evidence** — `--pause` called `set_enabled`, which is the registry half alone (its own doc says
  so). `docs/decisions.md`'s "`p` writes both switches" already states "Neither switch alone is
  enough" — so a delegated pause left the far agent running with autopilot still armed, and
  `session_ops::describe` gave it the SAME word the local three-part pause uses, which made the two
  indistinguishable to a human. Found by an independent reviewer agent.
- **Rejected** — leaving the CLI registry-only and renaming its outcome: the dashboard delegates
  `p` to it, so the key would mean two different things depending on which machine the row is on.
  Also rejected: keeping two implementations — that is precisely the drift `session_ops` exists to
  prevent, and the wording had already drifted.
- **Consequence** — `--pause` now needs the row's root and a driver, so it sits with the
  root-bearing verbs; a row with no root answers "is gone from the list" rather than half-pausing.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

