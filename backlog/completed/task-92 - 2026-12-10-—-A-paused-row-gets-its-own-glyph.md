---
id: TASK-92
title: 2026-12-10 — A paused row gets its own glyph
status: Done
assignee: []
created_date: '2027-01-02T11:02:30Z'
labels:
  - journal
dependencies: []
ordinal: 92000
workflow_history:
  - at: '2027-01-02T11:02:31Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `status_glyph` returns `PAUSED_GLYPH` (`⊘`) for a disabled row;
`status_category` is untouched, so the header tallies are too. One test in `tests/chrome.rs`, and a
rule in `docs/SPEC.md`.

**Why** — the user, scanning the list: *"the color is not that good to know whether it is active or
pause when you look fast"*. Correct, and worse than a colour problem: paused buckets as idle on
purpose, so it drew the IDLE GLYPH IN THE IDLE HUE. The only things telling it from a quiet-but-live
row were the row's dim and the word `paused` on the second line — and a fast look is line one, which
is the glyph and the name. The repo's own glyph table already states the rule this broke: every
bucket has its own shape, because hue alone is no distinction for a colour-blind reader.

**Evidence** — rendered the gallery fixture at 120x60, where the two paused sessions sit: `⊘
paused-release` and `⊘ paused-cleanup`, against `○ pending-design` (offline but still in play) and
`● hands-on`. They were below the fold at 120x32, which is part of why this went unnoticed. 1556
unit tests; no fallout, because the tallies do not come through this function.

**Two things I had wrong when I proposed it.** I told the user paused rows interleave with live ones
and offered to sink them — `row_order` already does, and its comment says "asked and answered by the
human", so I was offering work that was done. And I reached for the row's glyph only after checking
that `category_glyph` feeds the header tallies separately; had I changed the bucket instead, the
`○ N idle` count would have moved and a paused row would have started counting as something else.

**Follow-ups** — a live child of a paused parent is still drawn last, which `row_order`'s own
comment calls pinned rather than fixed.
<!-- SECTION:FINAL_SUMMARY:END -->
