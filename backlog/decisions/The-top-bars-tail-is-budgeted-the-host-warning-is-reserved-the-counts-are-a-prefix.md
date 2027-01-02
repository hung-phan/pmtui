---
id: decision-56
title: >-
  The top bar's tail is budgeted; the host warning is reserved, the counts are a
  prefix
date: '2027-01-02T10:55:01Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — everything after the daemon chip is admitted against the columns the top-right
  controls leave. A troubled host's warning is RESERVED first and never shed; the counts and the
  socket name are then admitted as a PREFIX of `running · stuck · idle · sock`, cut at the first
  entry that does not fit. `clip_to_width` backstops the line.
- **Evidence** — none of it was budgeted: `top_controls` checks only that the lead plus the
  controls fit, so the tail was truncated wherever the controls' left edge landed. Measured in the
  dogfood fixture: at 120 columns `○ 5 idle` was already cut to `○ 5`, at 110 `● 5 running` to
  `● 5 runn`, and at 80 the running count was a bare `●` with no number. The append order was
  running, stuck, idle, sock, THEN the host warning — so the warning died FIRST, ahead of a dim
  socket name, while `docs/SPEC.md` already said the top bar names an unreachable host. The
  function's own doc comment did not list the warning at all, and the existing test at 140 columns
  says in its comment that "what is under test here is the partition, not the clip boundary" — the
  boundary had never been tested.
- **Rejected** — ordering the warning first and leaving it in the race: it is also the LONGEST
  entry, so wherever the tail is tighter than its 21 columns it loses a race it is first in.
  Reserving is what "must say so" requires. Also rejected: best-fit admission, measured and worse
  than a prefix — at 110 columns it dropped `  · ● 5 running` (15 columns) and admitted
  ` · ○ 5 idle` (11) behind it, so a fleet with five sessions running read as
  `pmd DOWN · ○ 5 idle`. The tally is one fact in three parts and its idle part alone says the
  opposite of the truth; the same reasoning already keeps a countdown off an undriven row.
- **Three things an independent review caught before this shipped**, all measured, all now fixed
  and tested. (1) Folding each entry's `  · ` into its own format string — which is what makes the
  budget charge exactly what it draws — also folded in its STYLE, so the dot before `✕ n stuck`
  came out BOLD in the attention hue and the one before `● n running` green, where every separator
  on this line had been dim. Separators are their own dim `Span` again and the pair is charged.
  (2) The reservation was unconditional but delivery was not: with a need-you chip at 100 columns
  it left two columns, spent the whole tally on them, and drew a bare `…` that named nobody. A
  warning narrower than `WARN_MIN_COLS` is not drawn at all. (3) Only the FIRST troubled host was
  really reserved; hosts 2..n were pushed and then eaten by the clip, so a bar with three
  unreachable hosts said one, and the ellipsis read as that host's name being cut rather than as
  "there are others". It now names the first and counts the rest (`+2`).
- **Consequence** — the tail is monotonic in width: each wider terminal shows a superset, measured
  at 80/100/110 (no tally), 120 (running), 140 (running and idle), 160 (plus the socket). Between
  about 84 and 120 columns the labelled view tabs spend ~40 columns and crowd the tally out
  entirely; `TAB_LABELS_W` was chosen before this tail was budgeted, so revisiting that tier is a
  separate decision with its own measurement, not a side effect of this one.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

