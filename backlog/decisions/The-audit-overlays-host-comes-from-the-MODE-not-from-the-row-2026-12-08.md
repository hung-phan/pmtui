---
id: decision-75
title: The audit overlay's host comes from the MODE, not from the row (2026-12-08)
date: '2027-01-02T10:55:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `AuditSource` carries the `host` the mode captured, and both overlay titles use
  it. `App::decisions_seen` is keyed on `RowKey`. `session_ops::audit` is where `--audit` lives, so
  it refuses a job row like every write. `parse_remote_audit` truncates every list it READS.
  `remote_audit` is dropped when the overlay closes.
- **Why** — a review of the first cut found eight defects and was right about all of them. Two were
  the `(host, id)` family again: `AuditSource.view` is `None` the moment the row leaves the
  listing, and `refresh` runs every idle tick, so a title taking the host from the row collapsed to
  a bare id WHILE THE BODY WENT ON DRAWING that host's decisions, with a `decider unknown · idle`
  header above them. The mode owns the stash key, so it owns the title. And `decisions_seen` was an
  id-only CACHE KEY — one of the places that rule explicitly covers — so a look at the local
  `alpha` stamped the watermark the far `alpha` read, in both directions.
- **Reproduced on screen**, which is the part worth keeping: with the overlay open, the stub host
  was made to list nothing. The title held `@devbox` and the header said "devbox no longer lists
  this session · the decisions below are the last answer". Reverted to `source.view`, the same
  frame reads `Audit · alpha` over devbox's rows.
  `a_far_rows_overlay_keeps_naming_its_host_after_the_row_leaves_the_listing` COUNTS the chip,
  because a bare `contains` passes with the fix reverted.
- **The reader bounds what it reads.** `AUDIT_MAX` on the writer is a CEILING, not a cut: the
  ledger's own caps are 50 runs, 8 queued, 64 turns and 100 events, all at or under it, so a
  document pmd wrote can never reach it. The copy that works is in `parse_remote_audit` — the
  answer comes from another machine's `pmtui`, resolved off that machine's PATH, and a stale or
  hostile one can say anything. Same rule as the outbox collector: a write-time bound is not a
  control. FOUND WHILE FIXING the review's finding, not by the review.
- **A count must compare like with like.** The Decisions tab merges runs AND decision events, so
  `counted(rows.len(), totals.decider_runs)` printed a bare "130" for 120 runs plus 30 events — a
  real cut, silently — and "105 of 212" for the other shape, two numbers that do not divide. It
  says "· older not shown" instead, from a predicate over both source lists. The Turns tab keeps
  `N of M`, which is like-for-like.
- **Rejected** — nothing. Every finding was real; the four smaller ones (the unreachable host
  reported as needing an update, the queue's uncut total, the retained stash, the stale `truncated`
  claims in `AGENTS.md` and `--help`) are fixed as described.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

