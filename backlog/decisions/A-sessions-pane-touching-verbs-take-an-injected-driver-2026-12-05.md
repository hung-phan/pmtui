---
id: decision-93
title: A session's pane-touching verbs take an injected driver (2026-12-05)
date: '2027-01-02T10:55:41Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `session_cli::SessionDeps` carries `driver: &dyn Fn(&str) -> Box<dyn Driver>`,
  built from `--socket`. `real_driver` is the production one; `main.rs` passes it.
- **Evidence** — `--remove` and `--message` constructed `TmuxDriver::with_socket` inline, so the
  only way to reach either arm was a real tmux server. They were the two largest uncovered
  regions in the file (the gate measured it at 80% of regions), and the ignored integration
  suite cannot cover them because the per-file gate aggregates only the unit suites plus the
  `enter_routing` and takeover profiles.
- **Rejected** — covering them from `tests/integration/`: that would make the gate's number
  depend on which profiles `tests/coverage_test.sh` happens to aggregate. The seam is the same
  one `TmuxDriver::tmux` and `RemoteHost::ssh_bin` already are.
- **Consequence** — a new pane-touching verb must take the dep rather than build a driver.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

