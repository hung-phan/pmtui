---
id: decision-35
title: An invisible character does not break a marker (2026-12-09)
date: '2027-01-02T10:54:39Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "The decider boundary" group in `docs/decisions.md`.

- **Decision** — `segments` drops invisible characters before splitting (`is_invisible`: the soft
  hyphen, zero-width space and joiners, the LTR/RTL marks, the bidi embeddings and overrides, the
  word joiner and invisible operators, and the BOM).
- **Evidence** — none of them is alphanumeric, so each one SPLIT a token: a zero-width space inside
  `password` gave `pass` + `word` and the floor, which matches a segment exactly, saw neither. That
  hides an ASCII marker from an ASCII list using a character a human cannot see in the pane, and it
  is the one gap in this floor's ASCII-only matching that ASCII text can reach.
- **Rejected** — a `Default_Ignorable_Code_Point` property test. It would pull a Unicode table into
  a crate with no other use for one; these are the characters that survive a copy-paste into a
  terminal.
- **Rejected, separately** — NFKC folding, which would also catch the homoglyph and full-width
  spellings (Cyrillic `pаssword` with Cyrillic letters, or a full-width spelling). A marker written
  in another script can never match an ASCII list whatever the splitter does, so folding is a real
  behaviour change this floor has no evidence for. `docs/review-backlog.md` carries the open
  question.
- **Consequence** — stripping GLUES rather than separates, so a zero-width space inside `dropdown`
  leaves the single token `dropdown` and still does not hit `drop`, which is what the segment rule
  is for. An ordinary space beside an invisible one is still a separator.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

