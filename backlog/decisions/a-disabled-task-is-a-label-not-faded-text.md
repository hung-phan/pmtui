---
superseded_by: decision-332
updated_date: '2027-01-02T11:35:26Z'
id: decision-320
title: a disabled task is a label, not faded text
date: '2027-01-02T11:00:16Z'
status: superseded
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31, on a user's report that the scheduler's colours were "not good" when a task is turned
off.

**What was wrong.** The whole row took one `text_dim()` style, so the single row the person had
deliberately changed became the hardest text on the page to read, and `off` — dim text inside an
already-dim row — said "unimportant" when it means "this will never fire". The NEXT column also
computed and showed an occurrence for a rule that cannot fire.

**Chosen.** The state cell is its own span: `attention::state_off()`, a muted filled chip. The
task and folder keep the row's ordinary ink, and only the schedule columns dim, because they are the
part that no longer applies. NEXT shows an em dash.

**MEASURED, AND IT CHANGED THE DESIGN TWICE.** Hueing the ENABLED label looked like the symmetric
choice and is worse: across all 39 themes, `theme::live()` as text falls to 1.42:1 against the
backgrounds on `gruvbox-light`, where the ordinary ink holds 3.64:1 everywhere. No hue role survives
as text or as a chip on every theme — `muted` 1.44, `soft` 1.14, `accent` 1.77, `brand` 1.45 at
worst. So only the EXCEPTIONAL state is coloured, and the resting one keeps the row's ink.

I nearly rejected the chip on that same evidence, which would have been wrong: it measured 3.00:1 on
a SELECTED row and I read that against a 4.5 bar. The product's own shipped chips measure 1.14 to
1.80 by that metric, and `fill_soft`'s own comment cites 4.68 — so the figure that matters for a
REVERSED chip is the hue as a field against the glyphs showing through, which is 7.37:1 unselected
on `catppuccin-mocha`. The bar I was applying is not this codebase's.

`theme::fill` is REVERSED rather than `.bg()` precisely so a chip survives the list's
`highlight_style`, which is what a selected disabled row needs.

**Consequence.** A text-only assertion cannot see any of this. The tests read the buffer's CELLS —
and must index by cell, not by `str::find`, whose byte offset lands several columns past its glyph
on a line carrying box-drawing and em-dash characters. That mistake made the first version of the
assertion pass against anything.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

