---
id: decision-62
title: Chrome colours come only from theme roles, and `selection_bg` is measured
date: '2027-01-02T10:55:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — add a ROLE in `src/theme.rs` rather than a colour at a render site.
  `selection_bg` (`src/theme.rs:208`) takes `bg.active` when that stands further off `bg.base`
  AND still carries `text.primary` at 4.5:1, else `bg.selection`.
- **Evidence** — across the 39 shipped themes, `bg.selection` alone is a faint band in many
  (1.06:1 against the page in `github-light`); `bg.active` is stronger in 24 but WEAKER in 15,
  so taking it unconditionally dimmed `dracula`, `ayu-dark` and `night-owl`; and nine of those
  24 put row text under the readable floor. Net: 18 stronger, 21 unchanged, none regressed.
- **Rejected** — hue as the selection. An accent as the FILL leaves text at 1.24:1 in
  `catppuccin-mocha`, and an accent as the TEXT on the band fails 4.5:1 in 9 of the first 12
  themes measured: a terminal row has no border or elevation to lean on, and every accent in
  these palettes is a foreground-weight colour.
- **Consequence** — a test walks every theme. Severity is carried by glyph, word and badge as
  well as hue. Repaint the theme's pair over any rect a widget `Clear`s, and read an agent's own
  "default colour" as the theme's. No animated effects: a repaint happens because state changed.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

