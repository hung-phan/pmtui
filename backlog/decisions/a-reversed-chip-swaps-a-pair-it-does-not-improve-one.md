---
id: decision-326
title: a reversed chip swaps a pair, it does not improve one
date: '2027-01-02T11:00:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31, ANSWERING "a disabled task is a label, not faded text" (same day) on the one point that
entry got wrong — the rest of it stands.

That entry chose a muted `theme::fill` chip for `off` and justified it by noting the product's own
`fill_hard`, `fill_soft` and `chip_brand` measure no better. `pmtui-codex` rejected the reasoning:
reversing SWAPS the foreground and background rather than improving the pair, so the ratio is
unchanged, and "the shipped chips are also weak" is an argument that those are weak — not that this
one is legible. Measured from real truecolour captures across 39 themes: the selected chip is
2.999:1 on `catppuccin-mocha`, 1.439:1 on `rose-pine-moon`, and under 4.5:1 on **36 of 39**.

I had already measured the first of those numbers myself and talked past it by appealing to
precedent.

**Chosen.** `state_off()` is the row's ordinary ink with `BOLD`, and no fill. Weight makes the
label; colour cannot. No hue role survives as text across the themes — worst case `muted` 1.44:1,
`soft` 1.14:1, `accent` 1.77:1, `brand` 1.45:1, `live` 1.42:1 — and the ordinary ink's 3.64:1 is the
best available. Critically, [`selection`] sets only the BACKGROUND, so on a selected row this ink is
exactly what every other cell of that row already uses: the choice makes no legibility claim the
product was not already making everywhere.

**Unchanged, and confirmed by codex:** the em dash in NEXT, the ordinary ink on a disabled row's
task, and the enabled row left alone.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

