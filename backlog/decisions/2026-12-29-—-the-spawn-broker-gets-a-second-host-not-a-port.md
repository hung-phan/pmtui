---
id: decision-269
title: 2026-12-29 — the spawn broker gets a second host, not a port
date: '2027-01-02T10:59:10Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`pmtui broker` runs the broker with no dashboard, so a request is launched and harvested while no
dashboard is open. **Rejected:** moving the broker machine into `pmd` (several pull requests of pure
move before anything works). The machine already needs no terminal.

- The singleton-nonce test stays for dashboards. No nonce there means the singleton probe FAILED;
  a headless broker never probes, so it is marked explicitly (`brokers_without_ui`).
- No `--once`: a claim precedes every side effect, so a one-turn broker could claim and exit
  before it launches.
- `d` on a job row now needs the broker lock. `spawn.harvesting` serializes harvest and removal
  only inside one process. `pmtui session --remove` is NOT gated; that race is older than this.
- The headless host polls no remote host: each process has its own delivered-set, so a second
  one beside a dashboard would type a cross-host reply twice.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

