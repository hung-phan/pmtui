---
id: decision-59
title: The prose fields are a seam onto `ratatui-textarea`
date: '2027-01-02T10:55:05Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `src/bin/pmtui/composer.rs` decides only which library call each key means.
  Only `Enter` (submit) and `Esc` (leave) are intercepted; everything else goes to the library.
- **Evidence** — that is what keeps motions, kills, wrapping and undo from being reimplemented.
  `Shift+Enter` collapses to bare `Enter` under tmux, so three chords are bound for a newline.
  `^X^D` clears through `select_all` + `cut`, the library's own idiom, which makes the clear
  recoverable two ways — `cut` records history (`^u` undoes) and fills the yank buffer (`^y`
  pastes it back).
- **Rejected** — a per-field copy of the clear (every prose buffer can be emptied, so that is
  three copies of one library call), and a clear that cannot be taken back — it would be the one
  key in a composer that can lose typing.
- **Consequence** — the clear chip carries the HIGHEST rank in its scope, so when the bar must
  drop a KEY it goes before `Esc`, the only chip that says how to leave. But the WORDS go first
  for every chip at once: `KEYBAR_LABELS_W = 100` (`src/bin/pmtui/render/keybar.rs:25`), so
  under that width the bar is key-only and a fourth chip costs the composer its labels at 80
  columns. An overlay's key line is SILENTLY dropped if it does not fit its frame — the
  autopilot-goal variant reached 69 columns with `^X^D clear` and vanished whole — so adding a
  chord means re-measuring it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

