---
id: TASK-67
title: '2026-12-08 — the second review: my own fix had kept the wrong end of the list'
status: Done
assignee: []
created_date: '2027-01-02T11:02:05Z'
labels:
  - journal
dependencies: []
ordinal: 67000
workflow_history:
  - at: '2027-01-02T11:02:06Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `parse_remote_audit` now refuses an answer over 512 KiB before parsing it and
cuts each list with `keep_newest` instead of `Vec::truncate`. The "gone" header's second line is
drawn only for a far row (a local row's lists are empty by construction, so it sat above nothing),
both arms clip, the Turns tab reports a cut EVENT list because it draws events too, `--audit`'s
arm names its root honestly, and four tests were added for fixes that had none.

**Why** — a second reviewer checked the eight fixes from the first round. Seven were complete; the
reader-side bound I added for finding 5 was not. `Vec::truncate` keeps the HEAD, these lists are
oldest-first and the overlay tail-follows, so a far answer over the bound would have shown the
OLDEST decisions under a title saying "older not shown" — the opposite of what it displayed, and
the one defect here that could mislead a human about real data. It shipped past a green suite
because `parse_remote_audit` had no test at all.

**Evidence** — `a_far_audit_over_the_bound_keeps_its_newest_entries` fails on "the OLDEST 50 went"
with `truncate` restored. 1309 lib + 1492 bin tests, clippy `-D warnings`, fmt, repo contract. Six
doc claims corrected, including two of my own from the previous entry: the event cap EQUALS
`AUDIT_MAX` rather than sitting below it, and the Decisions tab reports a cut as a NOTE rather than
the `N of M` that entry promised.

**What is still a shortcut** — far-authored audit text reaches `Line::raw` unsanitized, as the
local ledger's own text does; the reach is what widened. Said so in source rather than left
implied.
<!-- SECTION:FINAL_SUMMARY:END -->
