---
id: decision-61
title: Attention styles use `REVERSED`, never `.bg()`
date: '2027-01-02T10:55:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — one module (`src/attention.rs`) owns every attention glyph, word, badge and
  style, and reaches backgrounds through `REVERSED` over the 16 named colours.
- **Evidence** — the list's `highlight_style` is applied AFTER row spans, so an explicit
  background flips to inverted text when the row is selected. And `REVERSED` buys area, not
  contrast: Red measures 2.69:1 on Gruvbox.
- **Rejected** — setting a background directly, and leaning on hue alone for severity.
- **Consequence** — severity must also ride on the glyph, the word and the badge.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

