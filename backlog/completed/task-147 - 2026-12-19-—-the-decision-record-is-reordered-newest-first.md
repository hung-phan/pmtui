---
id: TASK-147
title: 2026-12-19 — the decision record is reordered newest-first
status: Done
assignee: []
created_date: '2027-01-02T11:03:25Z'
labels:
  - journal
dependencies: []
ordinal: 147000
workflow_history:
  - at: '2027-01-02T11:03:26Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/decisions.md` is now a newest-first journal like this file: the 47 dated
entries were sorted newest-first and lifted above the topical sections, the two entries added
earlier today moved out of a topical section and into the journal, and the topical sections are
closed under "The undated foundation". Eleven positional cross-references became title references.
`AGENTS.md` carries the rule.

**Why** — the file ran three conventions at once (topical undated sections, a dated tail in
OLDEST-first order, and two entries in neither), so adding a decision meant choosing between them.

**Evidence** — 196 entries in, 196 out; 2126 distinct code tokens with no occurrence lost; no link
target lost; every body line byte-identical except the eleven repaired references and the charter's
own append-only sentence.

NOT DONE, AND DELIBERATELY: the prose was not compressed, and the undated entries were not dated. A
13-agent workflow tried both. Dating from git invented dates for 89 entries and changed 37 that
carried their own, three into self-contradiction, while deleting the charter paragraph that said
those entries have no date. Compression reached only 84-90% of the original length — the content is
paths, symbols, test names and measurements — and dropped both files' charters and paraphrased three
verbatim human quotes. Neither result was landed. → `docs/decisions.md`, "the decision record is
newest-first".

**Follow-ups** — none. `docs/progress.md` needed no structural change.
<!-- SECTION:FINAL_SUMMARY:END -->
