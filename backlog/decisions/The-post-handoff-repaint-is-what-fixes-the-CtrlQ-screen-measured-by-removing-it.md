---
id: decision-30
title: >-
  The post-handoff repaint is what fixes the Ctrl+Q screen, measured by removing
  it
date: '2027-01-02T10:54:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the repaint in `session::restore_tui` plus the run loop's
  `session::took_the_terminal()` clear is the mechanism behind "after Ctrl+Q the dashboard came
  back wrong". The competing explanation — an ssh `ControlPersist` master left in pmtui's process
  group, holding its terminal — is REFUTED, so multiplexing gets no credit for that fix.
- **Evidence** — both halves measured on 2026-12-06, because the two changes shipped in one commit
  and neither could be credited by reasoning. (a) A master established exactly as `remote::host`
  establishes one, by an `ssh -t` client running on a real tty (`/dev/ttys003`, pgid 2306), persists
  as `pid 2481, ppid 1, pgid 2481, tty ??`: its own session, reparented to init, controlling
  terminal RELEASED. It can neither write pmtui's terminal nor receive its terminal signals.
  (b) `tests/integration/terminal_handoff.rs` drives a real pmtui in a real pane, hands the
  terminal to an `$EDITOR` that clears the screen, prints a marker and leaves `ESC ) 0`,
  `ESC [ 2;10 r` and `ESC [ ? 25 l` set. It passes as shipped; with the reset and both clears
  removed it fails on the dashboard's OWN chrome being absent from the frame — the screen stays as
  the child left it, which is the "cannot interact further" report exactly.
- **Rejected** — leaving the attribution open. The honest cost of not knowing is that a later
  change can "simplify away" whichever half was load-bearing; one of the two had to be named by
  experiment, and removing a candidate is cheaper than reproducing a remote attach.
- **Consequence** — the ssh master needs no `setsid` wrapper, no process-group handling and no
  cleanup on exit; `host.rs` stays a command builder. Before touching `restore_tui` or the run
  loop's clear, run that acceptance test — it fails on exactly that regression, and it needs no
  remote host.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

