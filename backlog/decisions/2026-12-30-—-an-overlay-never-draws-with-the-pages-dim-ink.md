---
id: decision-294
title: 2026-12-30 — an overlay never draws with the page's dim ink
date: '2027-01-02T10:59:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** secondary text on an overlay is `attention::overlay_dim()`: the theme's body ink with
the `DIM` modifier, which the New session form already used. `text_dim()` stays for text on the page.

**Evidence:** a person on 0.5.0 opened the Scheduler's new-task form and saw no labels. `text_dim()`
is the theme's `text.dim` token, chosen against the page; an overlay sits on `bg.elevated`. Measured
over the 39 shipped themes, that pair is 1.0:1 in `tokyo-night-moon` (`#3b4261` on `#2d3f76`),
1.1 in `tokyo-night`, 1.2 in `nord`, 1.3 in `rose-pine` and `rose-pine-moon`, and at most 3.0 in 35
of them, before `DIM` lowers it further. Body ink on the same surface is 3.6:1 at worst.

**Alternative rejected:** `text.muted`, which is 1.5 in `tokyo-night` and 2.0 in `tokyo-night-moon`.
Also rejected: labels at full body ink, which reads as well but no longer separates a label from
its value.

**Consequence:** which quiet style to use depends on the background, so a new overlay takes
`overlay_dim()`. The same review rule covers `border.unfocused` as TEXT on an overlay (1.4:1 even in
the default theme), which hid the Answer overlay's scroll hint. The composer's placeholder takes the
overlay style on the page as well, because one buffer serves both. A test walks every overlay for
letters in either page ink.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

