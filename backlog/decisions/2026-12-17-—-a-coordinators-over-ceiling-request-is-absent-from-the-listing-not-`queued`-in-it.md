---
id: decision-167
title: >-
  2026-12-17 — a coordinator's over-ceiling request is absent from the listing,
  not `queued` in it
date: '2027-01-02T10:57:05Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Answers "a coordinator dispatches its queue and never meters it" (earlier). The wording landed was
`It reports `queued`` with step 1's listing as the established surface, which an independent review
showed is unreachable.

- **Decision** — the coordinator skill says the DISPATCH command reports `queued`, that such a
  request has no child yet, that it is therefore ABSENT from the listing, and that it is kept in
  `in_progress` and re-asked under its own request id.
- **Why** — `ChildStatus.state` is a `ReceiptState`, which has no `Queued` variant, and
  `status_word` maps nothing to "queued". Over the global ceiling the request is left UNCLAIMED, so
  it has NO RECEIPT, and `list_receipt_ids` lists only ids that have one. A coordinator following
  the landed wording would dispatch everything, collect with one `--status`, and silently LOSE
  every request over `MAX_LIVE_CHILDREN` — not see them as `queued`, but not see them at all.
- **Also corrected** — that entry's rationale said the `queued` detail string described the state
  to an AGENT. It does not: the string is built in `render_plain`, and `render_json` emits no
  detail field at all, while every shipped skill passes `--json`. The detail edit helps the HUMAN's
  plain line only. The removal of "while slots are free" stands on its own.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

