---
id: decision-183
title: 2026-12-18 — the coordinator trusts a child's summary on landing
date: '2027-01-02T10:57:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the coordinator skill no longer confirms a landing with
  `git merge-base --is-ancestor <work.commit> HEAD`; the child's summary says whether its work
  landed, and that is the answer. Amends "a child lands its own commit", earlier.
- **Why** — the human asked why the coordinator tracks the commit at all, and what happens without
  one. The check has nothing to read for a child that made no commit or ran outside a repository,
  and the skill gave the command without that condition. Offered "drop it" or "keep it when
  `work.commit` is present"; the human chose to drop it.
- **Cost accepted** — a child that wrongly claims it landed is not caught by the coordinator.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

