---
id: decision-9
title: The UI gallery launched its panes after writing its registry
date: '2027-01-02T10:54:13Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `launch_gallery_panes` runs BEFORE `seed_gallery`, and the settle gate reads the
  state WORD (`offline [A]`) rather than the `○` glyph.
- **Evidence** — every row in every captured frame read `offline`, including the five whose panes the
  fixture really launches. A debug dump proved the names, socket and registry roots all matched and
  the panes were present on the agent socket for the whole run. The cause is that liveness is
  recomputed only on an IDLE tick — `after_input` suppresses it after a key, because it shells
  `tmux has-session` per project — and the registry was written first, so the one refresh that
  loaded the rows saw zero panes and baked `session_live: false` in. Every gate after it was
  satisfied by the frame already on screen, so the dashboard was never quiet for 500ms again.
  Verified both ways: a 1200ms sleep after the launch fixes it, and so does swapping the two calls.
  The product is NOT at fault — reproduced by hand outside the fixture, one row with one pane reads
  live — and a user cannot reach it, because any state-changing action refreshes itself and any
  500ms of quiet repairs the view.
- **Why it went unseen** — `await_pane("the settled fleet")` tested for `\u{25cb} <id>`, and `○` is
  ALSO the glyph an OFFLINE row draws. The predicate was already true on the dead frame, so it
  returned on its first poll and proved nothing — and, by returning instantly, denied the dashboard
  the idle tick it needed. A gate that cannot fail is worse than no gate: this one made a broken
  fixture look verified for every capture in the gallery's life.
- **Consequence** — the gate is renamed for what it PROVES, which review had to narrow twice: no
  DRAWN DRIVEN row is dead. `[A]` is the necessary discrimination, because the three never-launched
  `pending-*` rows legitimately read `offline [S]`; that leaves `hands-on` — launched but
  `Tier::Standard` — uncovered, and the later `PENDING 4` gate does not cover it either, since a
  MISSING pane yields `agent_working == Some(false)` at once and lands it in PENDING exactly as a
  settled one does. Only rows the viewport draws can be read at all, so at 80x24 two launched `[A]`
  rows are below the fold. Enough to catch this bug; not enough to call the fleet settled.
- **Consequence** — nothing in the gallery can catch a pane that dies MID-RUN, because after the
  first good refresh the key-driven chain still never idles; a future state that must be observed
  mid-run needs a gate that can fail. The walk to `PENDING` was a fresh instance of the same
  mistake — it stopped when the WORD "PENDING" appeared anywhere, which a 120-column board draws
  while the selection is still in `AUTOPILOT` — and now stops on a SELECTED Pending card, the same
  read its gate makes, with a settle after each press because the capture lags the keypress.
  `PENDING_MEMBERS` had to be corrected for either read to mean anything: it listed `monitoring`,
  which is seeded `Tier::Autopilot` and therefore never in that lane, so both the walk and the gate
  would accept a selection in the WRONG lane. Three CI round trips found these in turn, because the
  gallery runs a size matrix and only 120x32 was ever run here — run `--sizes 80x24,120x32`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

