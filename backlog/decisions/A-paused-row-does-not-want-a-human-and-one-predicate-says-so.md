---
id: decision-16
title: A paused row does not want a human, and one predicate says so
date: '2027-01-02T10:54:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `render::row_wants_you` is `v.enabled && v.posture.needs_attention()`, and it is
  the ONE predicate behind the section header's `· N need you` count, `row_order`'s attention key
  and the row's loud glyph.
- **Evidence** — found by rendering the merged machine-grouped list against the real ten-session
  fleet, not by a test. `pmtui-codex` is PAUSED with a frozen `needs you` posture, so the new
  attention key lifted it to the top of its machine — above `gpubox`, which had moved eight weeks
  more recently — and the header read `2 need you` when only one row could be acted on.
  `display::status_category` has excluded a paused row from the status bar's needy chip since it was
  written, on the stated ground that "that count is a call to action about what is live", so the
  header was contradicting the bar two rows above it. The old `row_group` enforced the same
  precedence explicitly (`if !v.enabled { Paused }` came FIRST, commented "an explicit pause remains
  authoritative even if the frozen posture still needs attention"); the machine grouping dropped
  that arm and the precedence went with it.
- **Rejected** — counting a paused row and dimming it. The count is a call to action; a number a
  human cannot act on is worse than a smaller true one. Also rejected: reading the posture through
  `status_category`'s bucket numbers — a `u8` bucket is not a predicate, and the two would drift.
- **Consequence** — the header's count and the status bar's now derive from predicates that agree by
  construction. The row itself still says `paused` with its frozen question in the preview, so
  nothing is hidden. A test pins it and was checked by dropping the `v.enabled` conjunct.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

