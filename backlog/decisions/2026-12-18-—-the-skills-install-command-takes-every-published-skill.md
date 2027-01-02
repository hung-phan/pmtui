---
id: decision-193
title: 2026-12-18 — the skills install command takes every published skill
date: '2027-01-02T10:57:36Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `install.sh`, `skills::INSTALL_COMMAND` and the README run
  `npx skills add hung-phan/pmtui[#<tag>] -g -y -a claude-code -a codex` with no `--skill` list.
- **Why** — the list only repeated what the repo already says: the CLI skips a skill marked
  `metadata.internal: true` (the decider, and the repo's own UI-testing skill), and
  `tests/repo_contract_test.sh` keeps those marks. A list is one more place to update when a skill is
  added. Asked for by the user.
- **Evidence** — `npx skills add 'hung-phan/pmtui#v0.4.0' --list` found exactly the 4 user skills;
  a project install with no `--skill` installed those 4 and nothing else.
- **Rejected** — keeping the list as a guard: the internal marks are the guard, and they are tested.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

