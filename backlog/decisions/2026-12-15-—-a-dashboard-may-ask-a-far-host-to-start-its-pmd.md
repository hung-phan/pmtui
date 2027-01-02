---
id: decision-162
title: 2026-12-15 — a dashboard may ask a far host to start its pmd
date: '2027-01-02T10:56:59Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `pmtui session` accepts `--start-pmd` beside `--create` (Autopilot spec),
  `--tier autopilot` and `--restart` (driven row only), and starts that host's pmd if none holds
  the lease. The dashboard passes it from `n` on a host with Autopilot, `m` into Autopilot and `r`.
  Without the flag the CLI still only probes. The ensure and the detached spawn moved to
  `daemonctl::ensure_pmd_with` / `pmd_command`, shared with the dashboard's own `ensure_daemon`.
- **Why** — reported by the user: a session created on Autopilot on another machine did not run
  until they went to that host and started it, because nothing there started pmd. Asked which
  paths should start it, they chose create, `m` and `r`.
- **This reverses part of "a CLI may probe for one, never start one"** (the `--restart` and
  `--create` entries, earlier). That rule was about a CLI on somebody else's machine making a bigger
  move than its verb promised. The flag keeps that: the start happens only when the caller says
  so, and the dashboard says so only on a human's keypress on a host they configured. A script or
  an agent in a pane gets the old behaviour.
- **Rejected** — starting pmd on every far write (the flag would be the default and the rule
  gone); a separate `--ensure-pmd` verb (a second round trip, and a window where the row is
  Autopilot with no driver); starting pmd for a Standard restart (it launches without one).
- **Evidence** — CLI tests count starts through an injected `SessionDeps::start_pmd`: once for
  `--tier autopilot --start-pmd` after the dial, none without the flag, none when the dial is
  refused for a missing goal, none for an undriven restart, once for an Autopilot create, and a
  failed start named beside the outcome; `--start-pmd` on any other verb is exit 2. Remote-gate
  tests check the flag crosses for `m`, `r` and an Autopilot `n`, and not for a Standard `n`. A
  real far-side `session --create … --start-pmd` on a scratch registry and socket, with a fake
  `claude` on `PATH`, returned in 1s, left a detached `pmd` running and its pane launched.
- **From review** — the first cut started pmd BEFORE `--create` validated the folder, so a refused
  create left a daemon running with no row and said nothing; the start now runs after the row
  exists, and a refusal names any start that ran. It also broke `m` and `r` on a host with an
  older pmtui, which refuses the unknown flag (exit 2, `usage_error`): the dashboard now re-sends
  the verb once without it, which is exactly the old behaviour, and `r` sends the flag only for a
  row the dashboard sees as driven.
- **Limit** — not verified over a real ssh: the spawn detaches the way the dashboard's does (own
  process group, null stdin, output to `pmd.log`), and a host that kills a session's processes when
  the ssh session ends (systemd `KillUserProcesses=yes`) would still stop it. Resume (`Enter` on a
  paused remote Autopilot row) does not pass the flag yet.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

