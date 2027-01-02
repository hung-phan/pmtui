---
id: TASK-272
title: 2027-01-01 — highlights for the state and the host, measured per theme
status: Done
assignee: []
created_date: '2027-01-02T11:05:33Z'
labels:
  - journal
dependencies: []
ordinal: 272000
workflow_history:
  - at: '2027-01-02T11:05:34Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Follow-up on the entry below, same day: "Also label the host correctly. I prefer highlights for
ON/OFF and host." I had just argued that no hue can carry this cell, on figures measured for text.
A chip is not text — its field is measured against the page and the selection band — and on the
reporter's own theme a hue chip is plainly legible, which is why `pmd DOWN` reads fine for them.
"No hue works" was true of the WORST theme, and the product had been applying the worst theme's
answer to all 39.

`theme::chip_field(hue)` is now the second measured role, beside `selection_bg`: a field when the
hue clears 3:1 against BOTH the page and the band, `None` otherwise, where the caller falls back to
the ink-and-weight label. `live` and `accent.secondary` field one on 30 themes of 39, `brand` 29,
`muted` 12, `dim` 3 — `dim` bottoming at 1.00:1 on `nord`, so `off` is never a chip. Failures are
almost all light themes.

The `HOST` label needed no design work: it was always emitted, in `text_dim()`, so it was not
visible to read.

Two things cost a rewrite. A chip's field must HUG its label with the column padded around it —
padding inside the span stretched `here` to `@devbox`'s width. And a count tallied across themes is
racy, because `apply` sets a global and the suite runs in parallel: measured 30 for `brand` under
the full suite, 29 filtered. The counts are prose; the per-theme assertion is race-proof because
both its sides read the same global at once.
→ `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
<!-- SECTION:FINAL_SUMMARY:END -->
