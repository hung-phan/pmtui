---
id: decision-34
title: >-
  An acronym runs into the word after it, and the hard floor matches a segment
  (2026-12-08)
date: '2027-01-02T10:54:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "The decider boundary" group in `docs/decisions.md`.

- **Decision** — `advise::preflight::segments` splits at a second boundary: an uppercase
  character with an uppercase predecessor AND a lowercase successor starts a new segment. So
  `AWSCredentials` is `AWS` + `Credentials`.
- **Evidence** — the splitter's own comment said "camelCase / ACRONYMWord boundary" while only
  the camelCase hump was implemented, so every uppercase character in `AWSCredentials` had an
  uppercase predecessor, nothing split, and the one segment lowercased to `awscredentials` —
  which matches neither `credential` nor `credentials`. The floor matches a segment EXACTLY (that
  is what keeps `author` from hitting `auth`), so a marker inside such a run was invisible.
  `hard_floor_hit_in` is the only lexical guard for a native terminal dialog, whose question is
  pane-scraped and routinely carries an identifier. The existing test built only a camelCase
  probe, so the claim in the comment went unmeasured.
- **AND A TOKEN THAT SPLIT IS EMITTED WHOLE AS WELL**, which is what keeps the boundary from
  COSTING coverage. It cannot tell a marker's own last letter from the first letter of a following
  word, so on its own it cut `PERMISSIONs` to `PERMISSIO` + `Ns` and the floor STOPPED seeing
  `permissions` — and the same for every caps-spelled inflection the marker list deliberately
  spells out: `TOKENs`, `SECRETs`, `MIGRATIONs`, `PUSHed`, `MERGEd`, `DEPLOYed`, `ADMINistrator`.
  Review measured all of them over ~70 inputs against a replica of the real function. That is a
  STRICT LOSS on a guard whose stated failure direction is over-triggering, so the first cut of
  this change was net worse than no change. Emitting the whole token restores every one, and it
  can only ADD a hit: a whole token reaches the floor only when it split, and a token that equals
  a marker never splits.
- **Rejected** — substring matching, which is what the segment rule exists to avoid.
- **Consequence** — the split fires only when a lowercase FOLLOWS the capital, so a bare
  acronym stays whole (`AWS` is one segment). Over-triggering costs one escalation to a human.
  The floor is ASCII-ONLY — the guards are `is_ascii_uppercase`/`is_ascii_lowercase` while the
  token loop is Unicode, so a non-ASCII capital glues a token and a homoglyph spelling can never
  match. The marker list is ASCII English, so that is a property of the whole design rather than
  of this boundary; `docs/review-backlog.md` carries it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

