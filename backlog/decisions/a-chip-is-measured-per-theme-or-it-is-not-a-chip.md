---
id: decision-332
title: a chip is measured per theme, or it is not a chip
date: '2027-01-02T11:00:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, on the same user's follow-up: "Also label the host correctly. I prefer highlights for
ON/OFF and host."

ANSWERING "a column a reader cannot find is not a column" (2027-01-01, same day), "a reversed chip
swaps a pair, it does not improve one" (2026-12-31) and "a disabled task is a label, not faded
text" (2026-12-31). All three are right about what they measured. All three answered the question
"hue or no hue" as if it had one answer for 39 themes.

**What was asked, and why the refusal was wrong.** The two December entries concluded that no hue
can carry this cell, and I had just shipped a weight-and-shape label on that basis. The user looked
at it and still wanted highlights. They are right: on `catppuccin-mocha` a hue chip is perfectly
legible, which is why the product's own `pmd DOWN` and ` pmtui ` chips read clearly on their
screen. "No hue works" was never true of their theme — it was true of the WORST theme, and the
product had been applying the worst theme's answer to all of them.

**The label half was not a design question at all.** The `HOST` header was always emitted; it was
drawn in `text_dim()` with the rest of the header, so it was not visible to read. "Label the host
correctly" is fixed by the entry below this one.

**Chosen.** `theme::chip_field(hue) -> Option<Style>` — the SECOND measured role, for exactly
[`selection_bg`]'s reason: the decision belongs to the role, not to a render site, and it can only
be made by measurement. It returns a field when the hue clears `CHIP_MIN` (3.0) against BOTH the
page and the selection band, and `None` otherwise, where the caller falls back to the ink-and-weight
label. So the user gets the highlight on their theme, and the product makes no promise it cannot
keep on a theme that would swallow it.

3.0 rather than 4.5 because a chip is a solid block carrying a short label, which WCAG reads as the
large-text / non-text case, and the word inside it is legible by weight and shape as well.

BOTH backgrounds are required. A chip is drawn twice over — once on the page, once under the
selection band — and a hue that clears the page can still vanish under the band, which is precisely
what "a reversed chip swaps a pair" measured and what a page-only bar would have missed again.

**MEASURED across all 39 shipped themes**, field against page and against band:

| role | worst page | worst band | fields a chip on |
|---|---|---|---|
| `live` | 2.29 (`ayu-light`) | 1.42 (`gruvbox-light`) | 30 / 39 |
| `accent.secondary` | 2.78 (`catppuccin-latte`) | 1.46 (`gruvbox-light`) | 30 / 39 |
| `brand` | 2.34 (`catppuccin-latte`) | 1.45 (`catppuccin-latte`) | 29 / 39 |
| `muted` | 2.18 (`ayu-light`) | 1.44 (`rose-pine-moon`) | 12 / 39 |
| `dim` | 1.64 (`tokyo-night-moon`) | 1.00 (`nord`) | 3 / 39 |

The failures are almost entirely LIGHT themes, where a pale field leaves the glyphs showing through
it nothing to stand against. `dim` at 1.00:1 on `nord` is a field a reader cannot see is there.

**Consequence.** `on` is a `live` chip where the theme fields one, else the weighted ink. `off` is
NEVER a chip: no hue carries it, and beside a filled green chip the hollow ring and the weight are
contrast enough. The host is an `accent.secondary` chip, the role for "metadata that must read as
distinct from a title without competing with it".

A CHIP'S FIELD HUGS ITS LABEL AND THE COLUMN IS PADDED AROUND IT. Padding inside the styled span
stretched a short machine's field to the width of the longest, so `here` beside `@devbox` drew a
block four columns wider than its own word. The gap between two chips is its own unstyled span for
the same reason.

**And a count across themes is not a test.** `theme::apply` sets a global and `cargo test` runs in
parallel, so a tally accumulated ACROSS iterations is not reproducible: measured 30 for `brand`
under the full suite and 29 when filtered. The per-theme assertion is immune, because both of its
sides read the same global at the same instant and a race moves them together — which is why
`every_theme_selection_band_is_no_weaker_and_no_less_readable` asserts no totals either. The counts
above live in prose. For the same reason the RENDER test does not switch themes to reach the
fallback: a switch mid-test corrupts whatever another test read at that moment, and a restore
cannot close that window.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

