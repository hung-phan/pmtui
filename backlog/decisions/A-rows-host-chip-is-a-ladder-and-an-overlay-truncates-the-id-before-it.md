---
id: decision-18
title: A row's host chip is a ladder, and an overlay truncates the id before it
date: '2027-01-02T10:54:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the `@host` chip on a row's state line is built by `render::host_chip` as the
  WIDEST form that fits: the configured label as given, then the same without any `user@`, then its
  first dot-separated component, then a TAIL-KEEPING `truncate_left`. Its budget reserves
  `ROW_AGE_COL_W`, and below `HOST_CHIP_MIN` (8) it is EMPTY. Every overlay that acts on a session
  names the host through `render::overlay_title`, which truncates the ID to that overlay's own
  budget FIRST and appends the chip after it.
- **Evidence** — the user reported "when we manage the UI, I don't see we have indication on which
  session that is". The chip existed but was admitted only if the WHOLE configured label fit:
  `if left >= w`. An unlabelled devbox target is
  `me@dev-dsk-me-1a-0b1c2d3e.us-west-2.example.com` — 54 columns against roughly 22 left on
  a 36-column sidebar — so the test was false and the chip was silently dropped for EVERY remote
  row in their fleet of ten. Rendered against the live host before and after on a scratch socket:
  before, the state line read `paused [S]` and named no machine; after,
  `paused [S] @dev-dsk-me-1a-0b1c2d3e  9w`.
- **Three defects in my own first cut, all found by an independent review rather than by a test** —
  (1) the chip was given `left - ROW_AGE_COL_W` but the last rung was `truncate(.., w.max(1))`, so
  at a 24-column terminal (4 columns left) it drew a bare `…` and spent the reserve anyway; a floor
  of 3 still drew `@…e8`, hence 8. (2) `managed_id` decorated the id and left each overlay to
  truncate the result against its own hand-counted 18–28 column budget, which put the host at the
  TAIL: `pmtui-9a2adb90 @d…` for an ordinary id and `my-long-session-name-he…` — no machine at all
  — for a folder-name id, defeating the whole point. Every fixture used a five-column id, so no
  test could see it. (3) the decorated id was also passed into the rename overlay's
  `current: {}` line, which reports the display NAME beside a note saying an empty save restores
  the id, so it misreported both.
- **Rejected** — shortening unconditionally to the first component: that mangles a label a human
  chose (`box.invalid` → `box`) and turns an IPv4 literal into a different machine (`10.0.0.5` →
  `10`). Head-truncating the last rung: every box in a fleet shares its prefix and differs in a
  trailing hash, so the head is the one part they have in common. Making `RemoteHost::display`
  return the short form: it is the MATCH KEY three delegation sites and the preview look a host up
  by, and two targets can share a short name — a collision there routes `--remove` to the wrong
  machine.
- **Consequence** — the host chip is shed only when it cannot name a machine, so AGENTS.md's row
  budget has a third near-fixed item. Five renderers gained a `host: Option<&str>` parameter rather
  than taking a pre-decorated string; a future overlay must do the same, not re-decorate. The
  MODEL PICKER is deliberately not covered: `begin_model_pick` reads the LOCAL registry and refuses
  a remote row before the picker opens, which is the "a prompt is local, the write is delegated"
  family — fix that gate before adding a chip there. A test that an overlay names its host must
  COUNT occurrences (two, one being the row behind it): a bare `contains` passed with the fix
  reverted, and an adjacency match on `{id} @host` fails for the long id that mattered.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

