---
id: decision-71
title: >-
  A registry write that bypasses the lease gets a contract test, not a list of
  sites (2026-12-08)
date: '2027-01-02T10:55:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `edit::apply_cadence_edit`, `spawn_harvest::pin_codex_thread`,
  `spawn_harvest::disable_row` and `spawn_phases::record_worktree` now go through
  `Registry::try_update`, and `tests/repo_contract_test.sh` FAILS if any `.save(` appears outside
  `src/registry` and the test trees.
- **Why** — four hand-rolled `load → mutate → save` paths had accumulated against an invariant
  `AGENTS.md` states and `try_update`'s own doc repeats: the atomic replace stops a TORN file and
  does nothing about a LOST UPDATE, so a leased writer committing between the load and the save had
  its row silently discarded. A review found all four; a list of four sites would rot, so the rule
  is enforced mechanically.
- **Evidence** — the contract test names the file when one site is put back, checked by doing it.
  Zero `.save(` callers remain outside the registry module.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

