---
id: decision-57
title: The preview head has a width budget, and the mode is offered first
date: '2027-01-02T10:55:02Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `preview_head`'s identity line admits each optional fact against the columns
  left, in the order **mode → waiting age → decision count → engine → cadence**, with
  `clip_to_width` as the backstop so any cut that remains ends in `…`. The badge, the machine chip
  and the control owner are never shed. The SESSIONS row's second line already works this way
  (`project_row_detail`); the head did not.
- **Evidence** — the head had no budget at all: `line1` went straight into `Line::from`, so
  ratatui clipped it AT THE BORDER, mid-word and silently. Measured through
  `scripts/pmtui-dogfood.sh`: at 120 columns `… · claude · autopil`, at 100 `… · ⧗ waiting 3m ·
  1 decisio`. The mode lives in that tail, so at 100 the preview could not say whether pmd was
  allowed to answer for the selected row, while the SESSIONS row one pane left still showed `[A]`.
  After the budget: `· ⧗ waiting 3m · 1 decision · autopilot` at 120 and `· ⧗ waiting 3m ·
  autopilot` at 100.
- **Rejected** — clipping alone, with no shed order. It ends the cut in an ellipsis but still
  loses the mode, so it fixes the symptom and not the defect.
- **Consequence, and the trap worth keeping** — **admission is greedy, so the order facts are
  OFFERED in IS the priority order, and it is deliberately not the draw order.** A first version
  offered the age and the count before the mode; at 110 columns that admitted `2 decisions` (14
  columns) and then refused BOTH the mode (12) and the engine (9), leaving 8 columns unused — the
  comment above it claimed the mode "outranks all four" while the code did the opposite, and the
  full unit suite was green under either order. An independent review caught it. A later change
  that adds a fact to this line must insert it in the admission sequence, not only in the draw
  loop, and `the_preview_head_offers_the_mode_before_the_facts_that_outrank_nothing` is the guard.
- **Also changed, deliberately** — the waiting age and the decision count were one span; they are
  two now, so the `·` between them is `dim` like every other separator on the line instead of
  inheriting the attention hue and bold. A narrow head can therefore show the age with no count,
  which the one-span version could not: the glyph and the stops block below still say what waits.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

