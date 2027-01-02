---
id: decision-13
title: The task lanes read most-wanted first
date: '2027-01-02T10:54:17Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `BoardColumn::ALL` is `NeedsYou, Working, Autopilot, Pending, Paused`. It was
  `Paused, NeedsYou, Pending, Autopilot, Working`.
- **Evidence** — seen while using the dashboard against a real fleet of nine paused sessions and one
  needy one: `2` opened on `PAUSED 9` and the session asking for a human was the SECOND lane, off
  the left of a narrow terminal's window.
- **WHAT THIS BUYS IS THE OPENING FRAME, NOT A GUARANTEE — and the first draft of this change said
  otherwise in four places.** `sticky_window_start` windows on the SELECTED lane, so a narrow board
  pages in BOTH directions: one `l` into `PAUSED` scrolls `NEEDS YOU` off the screen, and this
  change's own `board_viewport.rs` tests pin exactly that. The claim "the lanes that want a human
  survive a narrow terminal" was written into `docs/SPEC.md` as a normative guarantee, plus
  `README.md`, `docs/GUIDE.md` and two code comments; review falsified it with one keypress. All
  five now say the board OPENS on that order, which is true because the selection starts at index
  0 — and even that is not a guarantee, since `arrange_lineage` can put a paused parent carrying a
  needy child first.
- **Why it drifted** — `docs/SPEC.md` scoped "shows what needs attention first" to the SESSION view
  and said nothing about these lanes, so the two views were free to disagree. The spec now states
  the lane order and the paging direction.
- **Rejected** — sorting lanes by how many cards each holds. It moves the lane a human learned the
  position of, and a board whose columns reorder under you is worse than one whose first column is
  occasionally empty.
- **Consequence** — `tests/integration/ui_gallery.rs` walked to `PENDING` with one `l` press. It now
  loops, because horizontal navigation skips EMPTY lanes and the number of presses is therefore not
  a constant: a single `l` landed in `WORKING` and the settle wait then timed out on a pane that was
  in fact correct.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

