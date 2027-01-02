---
id: decision-197
title: >-
  2026-12-19 — the decision record is newest-first, and the undated entries stay
  grouped
date: '2027-01-02T10:57:41Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `docs/decisions.md` is a newest-first journal, like `docs/progress.md`. A new entry
  goes at the top. The 47 dated entries were reordered newest-first and lifted above the topical
  sections, which are now closed under "The undated foundation". Entry text is VERBATIM apart from
  eleven cross-references.
- **Why** — the file ran THREE conventions at once: 14 topical sections of undated `###` entries,
  then 47 dated `##` entries in OLDEST-first order (the reverse of `progress.md`), and two entries
  added on 2026-12-19 that went into a topical section and so joined neither sequence. Adding a
  decision meant choosing between them. One 2026-12-17 entry was also already misfiled after the
  12-18 block.
- **Rejected** — DATING THE UNDATED ENTRIES FROM GIT, which was tried and measured wrong. A
  first-commit date is not a decision's date, and an adversarial audit found it invented dates for
  89 entries and changed 37 more that carried their own, three into self-contradiction (entries
  citing "the 2026-12-17 entries" became 12-17 themselves). The charter had already said these
  entries have no date and that version markers are the dating that exists; the reorder deleted that
  very paragraph. Also rejected: COMPRESSING THE PROSE. Twelve agents rewrote both files to a fixed
  four-bullet shape and reached only 84–90% of the original length, because the content is paths,
  symbols, test names and measurements. The same audit found the charters of both files dropped and
  three verbatim human quotes paraphrased. A 10% saving is not worth a lost quote.
- **Consequence** — cite an entry by TITLE and date, never by "above" or "below": eleven positional
  references ("the entry above rejected `skip_serializing_if`") had to be repaired here, and they
  break again on any reorder. `docs/progress.md` was left alone — it was already newest-first and
  correctly shaped. Verified: 196 entries in and 196 out, 2126 distinct code tokens with no
  occurrence lost, no link target lost, and every body line byte-identical except the eleven
  repairs and the charter's own append-only sentence.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

