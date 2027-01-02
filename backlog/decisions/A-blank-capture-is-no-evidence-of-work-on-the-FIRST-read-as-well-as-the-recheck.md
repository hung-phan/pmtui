---
id: decision-87
title: >-
  A blank capture is no evidence of work, on the FIRST read as well as the
  recheck
date: '2027-01-02T10:55:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `run_list`'s first pass sets `working: Some(true)` only when the capture has
  content AND classifies `Busy` (`src/bin/pmtui/message_cli.rs`). An empty one arms nothing and
  changes nothing, so the row keeps whatever the turn-signal file said — `null` for a Standard row.
- **Why** — two correct rules composed into a false green. `capture_tail_styled` maps a NONZERO
  TMUX EXIT to `Ok("")` (`src/tmux/real.rs`) so the render path can degrade, and `classify_with`
  answers `Busy` for a capture with no content at all (`src/tmux/activity.rs`) so a pane it cannot
  read is never called idle. Read as evidence of WORK, the pair reports a pane that vanished
  between `has-session` and the capture — or one that has not drawn its first frame — as a working
  agent, to every peer calling `--list` and every remote dashboard. The frozen-ledger correction
  then overwrites that row's real `needs you` posture with `working`, so a session that DOES need a
  human stops asking. The recheck pass already carried this guard; the `Busy` arm did not.
- **Found by review**, not by the suite: the same "do not trust a capture" rule the corpse fix
  established, reached through a different door. Pinned by
  `a_listing_does_not_read_a_blank_pane_as_work`, checked by reverting the guard.
- **Rejected** — treating an empty capture as `Some(false)`. A read that failed says nothing in
  EITHER direction, and `null` is the field's word for that.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

