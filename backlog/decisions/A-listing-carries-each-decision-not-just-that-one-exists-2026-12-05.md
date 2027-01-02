---
id: decision-95
title: A listing carries each decision, not just that one exists (2026-12-05)
date: '2027-01-02T10:55:44Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `SessionSummary` carries `stops`, so `message --list --json` reports each open
  decision's question and options. `remote_view` passes them through, which gives a remote row the
  preview's Stops block and lets `s` open Answer. The answer is delegated to
  `pmtui session --answer <text> --stop <id>`, with `resolve_answer` run on the DASHBOARD side.
- **Evidence** — a remote row read `NEEDS YOU` and blocked the human with nothing to act on
  (user: *"the prototype display needs you and it block me, but our host doesn't display those
  information for me to select as well"*). `needs_you` is a boolean; the question lived only in
  the far ledger.
- **Rejected** — resolving the answer on the far side: only the dashboard knows whether the human
  meant the text they typed or the option they highlighted, and that precedence is already
  `resolve_answer`'s. Also rejected: a new published stop type — `state::Stop` is already the
  display projection, so the one thing it lacked (`needs_attach`) was added to it instead, as the
  single field there that no file writer sets.
- **Consequence** — `OpenStop::requires_attach` is now the ONE predicate for "only the pane can
  settle this", read by the dashboard, the projection and the listing. A pane dialog still refuses
  remotely, which is why that flag is on the wire at all.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

