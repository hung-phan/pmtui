---
id: decision-1
title: >-
  The rules move to `docs/DESIGN.md` and `docs/INTERFACES.md`; AGENTS.md keeps
  the short list
date: '2027-01-02T10:53:50Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the long invariant sections and Code Organization move word for word to
  `docs/DESIGN.md`; the Spawn, Message and Session command surfaces, with their exit-code tables,
  move to `docs/INTERFACES.md`. `AGENTS.md` keeps how to develop here plus a short "Invariants That
  Bite" list, each bullet linking to the section that states the full rule. All three files carry a
  Table of Contents in the style of `docs/SPEC.md`.
- **Supersedes** — "AGENTS.md carries rules; the evidence lives here", which rejected moving the
  invariants out because a file nothing auto-loads is a file an agent chooses not to read. That
  risk is answered by the short list: the rules that stop data loss are still in the auto-loaded
  file, and each names where its detail lives. The module map (this file's charter) and the
  exit-code tables (the `ready` entry above) now live in `docs/DESIGN.md` §9 and
  `docs/INTERFACES.md`.
- **Why** — the human: "I feel like the AGENTS.md looks complicate then necessary. For the part
  that related to design and interfaces, we should have a file under docs. and in AGENTS.md, we can
  link them."
- **Evidence** — `AGENTS.md` went from 890 lines to 243. A script compared the old file
  against the union of the three new ones: every backticked identifier and every ALL-CAPS phrase is
  present, and every old line is present verbatim except renumbered headings, the reworded
  invariants preamble and three cross-references turned into links. A fresh reviewer found no lost
  rule and five over-broad summary bullets, which were corrected.
- **Rejected** — trimming the rules while moving them: the previous restructure showed that an
  edit for brevity drops constraints, so the move is verbatim and pruning is a separate change.
- **Consequence** — a changed rule is edited in `docs/DESIGN.md` or `docs/INTERFACES.md`; a
  short-list bullet in `AGENTS.md` changes only if the rule it summarises changes.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

