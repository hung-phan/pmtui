---
id: decision-63
title: The preview fits the agent's own terminal to the preview's TEXT width
date: '2027-01-02T10:55:09Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `fit_agent_pane` (`src/bin/pmtui/app/mod.rs:547`) sizes the agent pane to
  `preview_text_cols` (`src/bin/pmtui/render/preview/log.rs:274`), deduped per
  `(row, cols, rows)`, so the agent wraps its own lines where the text ends.
- **Evidence** — the renderer INSERTS a two-column gutter in front of each captured row, so
  fitting to `inner_w` made every full-width row `inner_w + 2` and pushed its last two columns
  past the border with no gap — which reads as a broken pane rather than a narrow one. Measured:
  `resize_window` flips tmux to `window-size manual`, and a window resized to 70 stayed 70 under
  a 180-column client.
- **Rejected** — cutting lines as the mechanism. `clamp_line_cols`
  (`src/bin/pmtui/render/preview/log.rs:290`) survives as a BACKSTOP only: a pane cannot be
  resized while a human is attached (their client owns the size), so a 200-column row still
  arrives for a 70-column region and is cut at the margin rather than at the rule.
- **Consequence** — one function owns that number, because a row wrapped for one width and drawn
  at another is the same overflow again. Every attach path calls `set_window_size_auto`
  (`src/tmux/real.rs:693`) FIRST, and the run loop forgets the fit so the next frame re-fits.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

