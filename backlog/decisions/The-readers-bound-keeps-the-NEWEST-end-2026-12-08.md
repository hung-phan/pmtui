---
id: decision-76
title: The reader's bound keeps the NEWEST end (2026-12-08)
date: '2027-01-02T10:55:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `parse_remote_audit` refuses an answer over `MAX_AUDIT_BYTES` (512 KiB) BEFORE it
  parses, then cuts each list with `keep_newest`, which drains the oldest.
- **Why** — the first cut of this guard used `Vec::truncate`, which keeps the HEAD. These lists are
  oldest-first and the overlay tail-follows, so a far answer over the bound left the OLDEST rows on
  screen under a title reading "older not shown" — the opposite of what it showed, hiding exactly
  the decisions `v` was pressed for. It also made `docs/SPEC.md`'s "keeps the newest" false on the
  one path where a cut is reachable at all. A SECOND review of the fixes found it; the first review
  asked for the bound and I added it with the wrong end.
- **Bytes before lists**, because the cost is the parse: `Command::output` reads the far stdout to
  EOF and serde walks all of it on the UI thread, both before any per-list bound could apply. The
  outbox collector states the same rule, and the comment citing it was overstating what a count cap
  achieved.
- **Still a shortcut, and it says so in source** — the far-authored `question`, `options` and
  `model` reach `Line::raw` unsanitized, as the local ledger's own text already does. The REACH is
  what changed: an agent on another machine now paints into this terminal.
- **Evidence** — `a_far_audit_over_the_bound_keeps_its_newest_entries` fails on "the OLDEST 50
  went" with `truncate` restored, and `a_far_audit_over_the_byte_bound_is_refused` covers the byte
  gate. Both call `parse_remote_audit` directly: it had NO test, which is why the wrong end shipped
  past a green suite.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

