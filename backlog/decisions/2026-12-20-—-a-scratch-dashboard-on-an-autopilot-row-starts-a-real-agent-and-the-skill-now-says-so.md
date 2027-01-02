---
id: decision-205
title: >-
  2026-12-20 — a scratch dashboard on an autopilot row starts a real agent, and
  the skill now says so
date: '2027-01-02T10:57:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the product behaviour stands: `main.rs` runs `ensure_daemon_for_enabled_autopilot`
  BEFORE the dashboard opens, so autopilot means "it runs" even across a pmd crash or a reboot. The
  UI-testing skill changes instead.
- **Why** — the skill said "a seeded idle row launches nothing", which is true only below the
  autopilot tier, and step 6 tells you to seed exactly that tier to render a driven row. Measured by
  leaking it: after a scratch session, three `pmd` daemons and one `claude --permission-mode auto`
  REPL were still running against `/tmp` with every dashboard gone and no `n` or `enter` ever
  pressed. The skill's cleanup killed the two tmux servers, which the daemon and its REPL outlive by
  design — stopping pmd never kills a project terminal.
- **Rejected** — making pmtui ask before it starts a daemon, or skipping the startup recovery for a
  registry under `/tmp`. Autopilot that waits for a prompt is not autopilot, and a path that behaves
  differently for a test directory is a second product nobody verifies.
- **Consequence** — the skill names the exception, warns inside the recipe that triggers it, and
  kills the daemon by pid before either server. A contributor who presses nothing still checks.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

