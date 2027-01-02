---
id: decision-129
title: >-
  Human attach is tmux clients plus an intent marker, and an orphan is not a
  human
date: '2027-01-02T10:56:21Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "tmux driver, pane input and classification" group in `docs/decisions.md`.

- **Decision** — attach is detected by tmux clients plus a short-lived attach-intent marker.
  The foreground `tmux attach-session` carries `arm_parent_death`
  (`src/tmux/real.rs:462`), and `has_clients` (`src/tmux/real.rs:1087`) asks for
  `#{client_pid}` and counts only clients whose spawner is still alive
  (`src/tmux/orphan_client.rs`).
- **Evidence** — a child orphaned by a SIGKILLed dashboard keeps holding the client, so every
  `has_clients` reader saw a human who was gone: pmd deferred every tick and `s` refused, both
  silently, which parked a live row 47 h past its cadence. Measured on both platforms three
  levels deep: a dropped SSH connection hangs up the orphan everywhere, so only a death that
  leaves the terminal alive strands a client. On macOS `ps -o ppid=` then reads 1.
- **Rejected** — a reaper, or `detach-client`. `PR_SET_PDEATHSIG` has no darwin equivalent and
  that arm of `arm_parent_death` is an empty stub, so the READ was corrected instead: one
  change covers all eight callers (nudge gate, `s`, autopilot, forking, harvest,
  `message_cli`, refresh) with no detach that could evict a human mid-keystroke.
- **Consequence** — terminal liveness alone never means a human is present. A stale client is
  LEFT ALONE. `PPID == 1` is the one guess: a deliberately orphaned attach (`nohup`, `setsid`,
  `disown`) reads the same, judged rarer than a silently parked row. Every other unknown (an
  unreadable ppid) counts as a human, failing safe.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

