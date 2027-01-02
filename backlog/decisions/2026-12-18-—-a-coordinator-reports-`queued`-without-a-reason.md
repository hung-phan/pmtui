---
id: decision-185
title: 2026-12-18 — a coordinator reports `queued` without a reason
date: '2027-01-02T10:57:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the coordinator skill tells the worker to report a `queued` request as `queued`
  and give no reason, because the product cannot tell an unclaimed request from one waiting for a
  free child seat.
- **Why** — found using the product: a scratch conductor dispatched three jobs with `--wait 0`,
  read `queued`, and told its human "3 jobs queued (no child seat yet)" while one of sixteen seats
  was in use; the dashboard had simply not claimed them yet. `pending_detail` names both causes.
- **Rejected** — having the CLI pick the cause (it cannot see the live count without the
  dashboard's frame); dropping the seat cause from the detail text (it is a real cause).
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

