---
id: TASK-32
title: 2026-12-06 — A paused session was being counted as wanting a human
status: Done
assignee: []
created_date: '2027-01-02T11:01:30Z'
labels:
  - journal
dependencies: []
ordinal: 32000
workflow_history:
  - at: '2027-01-02T11:01:31Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render::row_wants_you` (`v.enabled && v.posture.needs_attention()`) is now the
one predicate behind the section header's `N need you` count, `row_order`'s attention key and the
row's loud glyph.

**Why** — found by rendering the merged list against the real fleet. `pmtui-codex` is paused with a
frozen `needs you` posture, so the new attention key lifted it to the top of its machine above a
session that had moved eight weeks more recently, and the header read `2 need you` when only one row
could be acted on. `display::status_category` has always kept a paused row out of the status bar's
needy chip — "that count is a call to action about what is live" — so the header was contradicting
the bar two rows above it. The retired `row_group` had enforced the same precedence explicitly, and
the machine grouping dropped that arm with it.

**Evidence** — before: `@…0b1c2d3e (10) · 2 need you`, with the paused `pmtui-codex` (9w) sorted
above `gpubox` (1w). After: `· 1 need you`, and `gpubox` is second. The test was checked by dropping
the `v.enabled` conjunct, which fails both halves.

**Follow-ups** — none. This is the kind of thing only using the product finds: the unit suite was
green across the whole change, and so was the real-tmux suite.

---
<!-- SECTION:FINAL_SUMMARY:END -->
