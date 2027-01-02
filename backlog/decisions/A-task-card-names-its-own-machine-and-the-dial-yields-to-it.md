---
id: decision-10
title: A task card names its own machine, and the dial yields to it
date: '2027-01-02T10:54:14Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the card's metadata line is `@host · folder · engine · dial`, the host is admitted
  FIRST, and each part after it is admitted only if it still fits. So a narrow card sheds the dial
  and keeps the machine.
- **Evidence** — asked for directly: *"The UI on task doesn't display useful information about host.
  I think we should have sth useful to understand where the coding session coming from similar to 1
  Session. we should sort them by host as well"*. The first implementation admitted the host LAST,
  after the folder, and was measured against the real devbox fleet: the 28-column `NEEDS YOU` card
  showed `@devbox · claude · auto` while every 26-column `PAUSED` card showed only
  `claude · standard` — `claude · standard` is 17 columns and leaves 9, and the chip needs 10 with
  its separator. The paused lane is where a real fleet keeps most of its rows, so the feature was
  absent exactly where it was needed. Found by using it, not by a test.
- **Why the card and not the section header** — a lane is a STATE, not a place. The rail can keep the
  host OFF a row because its SECTION carries it (that is its own decision, measured at 27 columns of
  repetition); the board has no host sections to inherit from, so the card is the only place the
  question can be answered.
- **Why not the card title** — the title bar has the room, and `overlay_title`'s shape was the
  obvious model. Rejected because it truncates the ID to pay for the chip: at 26 columns the id
  budget falls from 16 to 8, so `SoundTroopers` becomes `SoundTr…`. Identity is the one thing a row
  or card never shortens.
- **Rejected** — a row of its own on the card. There are spare rows only while a card has no task
  title, and the cards that HAVE one are the ones a human reads first.
- **THE BUDGET IS DYNAMIC, and the first version's fixed 18 columns was a second bug of the same
  shape.** Review measured it against the real UNLABELLED devbox target: `@…me-1a-0b1c2d3e` took
  18 of a 26-column paused card and the ENGINE went out with the dial, so a codex session was
  indistinguishable from a claude one. Nothing on the card, the lane or the cue names the engine, so
  it is the worst thing on that line to lose. The chip's budget is now what is left after the
  engine, capped at 18, which is what makes the ladder shorten a long target instead of evicting
  anything. The earlier measurement missed it because this machine's `pmtui.json` LABELS the host,
  and an 8-column `@devbox` left room for everything —
  `a_long_unlabelled_host_never_costs_the_engine` reproduces the unlabelled case at five lanes and
  fails on the fixed budget.
- **Consequence** — losing the DIAL costs little, but less than the first draft of this entry
  claimed: `AUTOPILOT` and `PAUSED` name it in their lane header, and `NEEDS YOU` and `WORKING` do
  NOT — their cues are `ACTION REQUIRED` and `IN PROGRESS`. Those are also the two lanes whose cards
  are widest, so the dial survives there in practice.
- **Consequence** — sorting needed NO code: the lanes filter `App::projects`, which `refresh` sorts
  with `row_order` (host first) and THEN runs `arrange_lineage` over — lineage reorders only within
  one host's group, so the grouping survives. `a_lane_draws_its_cards_in_projects_order` renders a
  board and pins the half the board owns; the first version of that test sorted a local vec and
  asserted `row_order` sorts by host, which pinned nothing.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

