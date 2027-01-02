---
superseded_by: decision-1
updated_date: '2027-01-02T11:07:06Z'
id: decision-147
title: AGENTS.md carries rules; the evidence lives here
date: '2027-01-02T10:56:42Z'
status: superseded
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "The undated foundation" group in `docs/decisions.md`.

Seeded 2026-12-04 and grouped by subject, because these entries have NO reliable date: they were
written up from `AGENTS.md`'s narrative bullets and from long rationale comments in source, so the
evidence predates this record and the version markers (`v0.1.15`, `claude 2.1.316`) are the dating
that exists. A first-commit date is NOT the decision's date, and dating them from git was tried and
rejected — it invented dates for 89 entries and contradicted this very paragraph.

Nothing is added here any more. New decisions go at the top of the journal above.

- **Decision** — an `AGENTS.md` invariant is one or two sentences plus, where the reasoning
  matters, `→ docs/decisions.md, "<entry>"`. What was measured, what was tried and reverted, and
  which bug it came from belongs in this file.
- **Why** — the human: "the AGENTS.md seems too much on internal details. It should have only
  guidance for development. For guidance or gotcha, we should keep it somewhere else". They were
  right, and `AGENTS.md` had said so itself since it was written ("Rationale goes in
  `docs/decisions.md`. Not here"). I was the main cause of the drift: single bullets had reached
  22 lines, carrying their own measurements and review history, and one had a sentence mangled by
  an earlier edit that nobody could parse.
- **Rejected: moving the invariants to `docs/invariants.md`.** `AGENTS.md` is auto-loaded through
  `CLAUDE.md`'s `@AGENTS.md`; the invariants are the rules that stop data loss, and a file nothing
  loads is a file an agent chooses not to read. The documentation table already assigns
  `AGENTS.md` "what will bite you", so the rules belong there — only the narrative did not.
- **Rejected: leaving it and promising to stop adding.** The drift was not one careless edit; it
  was the natural result of writing the evidence where the rule goes, every time.
- **Consequence** — 722 lines to 707, and the Invariants section from 368 to 353 with every rule
  kept. Checked mechanically: the heading lists are identical, no bullet was removed (129 → 130,
  the one split), four openings differ and all four are rewordings, and every
  `→ docs/decisions.md` pointer resolves to a real heading. A note at the head of the section
  states the form so the next edit does not re-bloat it.
- **THE FIRST CUT WENT TOO FAR, and an audit for LOST RULES is what caught it** — the one review
  I cannot do myself, because the question is what my own prose dropped. It found: the host-chip
  ladder had lost the IPv4 exception, which made AGENTS.md CONTRADICT `host_name`; the create-form
  bullet had lost four constraints (the `DirCompletion` cache key, "a tail of just `/` is never
  offered", the pick's lifetime, what `↑`/`↓` actually DO) and pointed at an entry that does not
  exist; the remote-writes bullet had lost `Stop::needs_attach`'s refusal, the
  `Applies::LocalAutopilot` chip rule and `f`'s local-first refusal; the four
  silence-is-not-death sites had become a bare count; and `RowKey`'s five reachability classes —
  selection, click, keybar chip, overlay, CACHE KEY — had become "sweep for the pattern" without
  saying where. All restored. Three pointers also named headings that do not exist, and my own
  line counts were measured against the wrong base.
- **A POINTER IS CHECKABLE, so check it.** `→ docs/decisions.md, "<entry>"` is only useful if the
  entry exists AND carries the evidence the bullet dropped. Three of eight did not. The check is
  mechanical: match each pointer against `^### ` headings in `docs/decisions.md`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

