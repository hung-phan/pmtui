---
id: decision-181
title: 2026-12-18 — a done child is applied by cherry-pick, not `a`
date: '2027-01-02T10:57:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — kept: a `done` job retires the moment it reports, as `docs/SPEC.md` says. The human
  chose this over keeping such a row until applied. What changed is the instructions: both skills
  now have the agent name `work.commit` for `git cherry-pick`, and `docs/GUIDE.md` says `a` applies
  only a row still on the list.
- **Why** — found running a real conductor end to end: three child jobs finished `done` on their
  own branches (12/12 tests pass combined), the conductor verified them and told the human to
  apply them with `a`, and there was no row to press it on. The retirement line already names the
  commit and branch, so the commit is never lost; only the advice was wrong.
- **Rejected, by the human** — keeping a `done` row with a commit until `a` or `d` (a SPEC change to
  the job-outcome table).
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

