---
id: decision-80
title: A padded column is padded in COLUMNS (2026-12-09)
date: '2027-01-02T10:55:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — the Remote-hosts list pads with `pad_cols`, the house helper, instead of
  `{:<width$}`; `render_confirm_create_dir` uses `truncate_left`.
- **Evidence** — the list computed its widths with `text_cols` and then padded the
  column-TRUNCATED result by CHARS, so a double-width label came out `label_w + k` columns wide and
  the final clip took the state word — the one fact the three-column split exists to show.
  Verified on screen at 100x28: an 18-column CJK label, a 6-column ASCII one and a mixed one now
  start their target column at the same screen column, with every state word intact.
- **Consequence** — `truncate_left(dir, 0)` still answers `"…"`, a one-column overflow, exactly as
  the hand-rolled code did. Pre-existing and pinned by `truncate`'s own test.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

