---
id: decision-331
title: a column a reader cannot find is not a column
date: '2027-01-02T11:00:31Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, on a user's second report that the scheduler's colours were "not good enough" — this
time with screen captures of the same list on and off, and the words "i don't see any highlight or
label" and "it is extremely hard to see".

ANSWERING "a disabled task is a label, not faded text" (2026-12-31) and "a reversed chip swaps a
pair, it does not improve one" (2026-12-31). Both of those entries are right about what they
measured and both fixed the wrong cell. They settled how the STATE should read and never looked at
the four columns around it.

**What the captures showed.** On the reporter's terminal (`catppuccin-mocha`) the header row
`NEXT WHEN ON HOST TASK FOLDER` was not visible, and on a disabled row the NEXT and WHEN columns
were not visible either. Both are `attention::text_dim()` — `fg(theme::dim())` AND
`Modifier::DIM`, the `text.dim` token dimmed again. That is the palette's quietest colour with
weight removed, and the sum is not text a person finds by looking. A reader who cannot find `WHEN`
cannot tell which cell holds the rule, so the whole list reads as one grey stripe, which is exactly
what the report said.

The same failure is already recorded one surface over: `overlay_dim()` exists because `text_dim()`
measures 1.0:1 against the raised surface in `tokyo-night-moon` — "an overlay never draws with the
page's dim ink". The page has the identical problem and nobody had said so.

**And `on` was not a label.** "a disabled task is a label, not faded text" established the state
cell's style correctly and drew it as a bare word in the row's own ink, beside five other cells of
that same ink. Weight alone separates `off`; nothing separated `on` at all.

**Chosen.** Three changes, all on the one axis the measurements leave open.

- `attention::column_head()` — the ordinary ink with `BOLD` — draws the list header. A header is
  the most structural text on the page and gets the most legible pair available.
- `attention::text_quiet()` — the ordinary ink with `DIM` — draws a column that must recede but
  still be read, and is what a disabled row's NEXT and WHEN now take. `overlay_dim()` delegates to
  it: one body, since it was always the same style. The INTENT of the older entry is kept exactly —
  the schedule facts recede because they no longer apply — and only the means change, from a
  quieter colour to less weight on the colour that works.
- `attention::state_label(enabled)` — `● on` / `○ off` — gives the state a SHAPE. A filled ring
  against a hollow one reads at any contrast, which is the property no hue here has, and it is the
  vocabulary `bucket_glyph` already uses. `attention.rs`'s own module doc has said from the start
  that "severity rides on the glyph and the word as well as the hue"; this is that rule applied to
  a state instead of a severity.

**WHY NOT COLOUR, AGAIN.** The figures in "a disabled task is a label, not faded text" are not
re-argued and not re-measured: across all 39 themes the worst case as text is `muted` 1.44:1,
`soft` 1.14:1, `accent` 1.77:1, `brand` 1.45:1, `live` 1.42:1, against the ordinary ink's 3.64:1.
Those numbers are why this entry reaches for weight and shape and leaves every hue alone. My first
plan here WAS to hue the cells — `live` for `on`, `muted` for the header — and the entry below had
already measured both of them wrong. That is twice now that the obvious fix for this view was a
hue, and twice that the palette refused it.

**Evidence for the fix.** Captured from a real tmux pane, `tmux capture-pane -e`, against a seeded
three-row list: the header is `ESC[1m` + `#cdd6f4` (`text.primary`) where it was `#7f849c`
(`text.dim`) + `ESC[2m`; a disabled row's rule is `ESC[2m` on `#cdd6f4`; `○ off` is bold
`#cdd6f4`. Columns hold at 140, 86, 85, 78 and 70 — the state cell grew from 3 to `ON_COLS` (5) and
`FIXED_W` with it, and `pad_cols` budgets the glyph by COLUMNS, so a `{:<5}` char pad would have
displaced every column after it.

**Consequence.** `the_header_and_a_disabled_rule_stay_on_the_one_ink_that_measures` reads the
buffer's cells for both claims; with `column_head()` reverted to `text_dim()` it fails on
`Rgb(127,132,156)` against `Rgb(205,214,244)`. A text assertion on the state cell must go through
`attention::state_label` rather than spelling `off`, or the glyph drifts from what the cell draws.

**Unchanged:** the em dash in NEXT, the ordinary ink on a disabled row's task, `state_off()`'s
weight-not-colour, and no fill anywhere.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

