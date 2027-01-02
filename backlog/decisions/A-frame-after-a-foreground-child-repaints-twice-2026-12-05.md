---
id: decision-96
title: A frame after a foreground child repaints twice (2026-12-05)
date: '2027-01-02T10:55:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `restore_tui` writes `RESET_INHERITED_MODES` (both character sets back to ASCII,
  the scroll region back to full, the cursor shown) before its clear, and
  `with_terminal_handoff` arms `session::took_the_terminal`, which the run loop consumes to clear
  once more before the NEXT draw.
- **Evidence** — reproduced after Ctrl+Q from a remote attach: the dashboard came back dropping
  characters at intervals ("test" read as " est") and showing a row as `paused [S]` while the host
  reported `enabled=true, autopilot, needs you` — so stale cells, not state. `restore_tui`'s own
  clear is not enough because a child's last bytes can still be in the tty's queue and land on the
  fresh frame, and ratatui then writes only the cells it believes CHANGED.
- **Rejected** — clearing on every frame (a full repaint per frame, for one frame's problem), and
  a flag on `App` (a dozen sites hand the terminal over and any one could forget it; the terminal
  is process-global as the flag now is).
- **Consequence** — one extra full repaint per handoff. `RESET_INHERITED_MODES` is for modes pmtui
  never SETS, so its own `Enable*`/`Disable*` pairs cannot undo them; add to it rather than to
  `suspend_tui`'s symmetry.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

