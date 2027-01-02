---
id: decision-66
title: '`[?]` is the honest tier chip for a dial nobody wrote'
date: '2027-01-02T10:55:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `tier_tag(None)` stays `"?"`. An absent `config.json` is reported as unknown, not
  as `[S]`, even though `pmd_drives_row(_, None) == false` makes the BEHAVIOUR Standard.
- **Why** — asked by the human: "what is tier fresh mean? why doesn't it update to S". `fresh` is
  the state word, not the tier; the tier was `[?]` because that session has no `config.json` to
  read. Guessing the dial is the defect `src/daemon/tests/autopilot_gate.rs` exists to prevent: of
  the two ways to be wrong, only one puts keystrokes into a live agent. `[?]` says "press `c`".
- **Open, not fixed** — how a session comes to exist with no `config.json` at all has not been
  investigated. The row works, and its dial is one keypress away, but a created session arguably
  ought to have its default written.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

