---
id: decision-148
title: 2026-12-10 — an open composer's border takes the accent
date: '2027-01-02T10:56:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `render_send_field` draws its border in `theme::accent()`; the dormant shelf keeps
  `theme::rule()`, so the two states differ by colour as well as by the caret and the keybar.
- **Why** — the human: "When we are entering the data, i think the border needs to have different
  color so client know we are focusing on it". Open and closed bands were both drawn in `rule`, and
  only the caret and keybar told them apart.
- **Rejected** — a thicker or double border: it changes the band's glyphs, and some terminal
  fonts draw those glyphs badly. A colour change leaves the layout alone.
- **Evidence** — `the_active_composer_border_takes_the_accent_and_the_dormant_shelf_does_not`
  fails with the change reverted. The real binary under tmux draws the shelf corner as
  `38;2;88;91;112` and, after `s`, as `38;2;203;166;247`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

