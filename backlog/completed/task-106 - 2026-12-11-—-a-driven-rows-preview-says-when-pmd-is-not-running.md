---
id: TASK-106
title: 2026-12-11 — a driven row's preview says when pmd is not running
status: Done
assignee: []
created_date: '2027-01-02T11:02:44Z'
labels:
  - journal
dependencies: []
ordinal: 106000
workflow_history:
  - at: '2027-01-02T11:02:45Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render/preview/log.rs` and `mod.rs`: with pmd down, a driven row with no
terminal reads `pmd is not running — r restarts it` instead of `pmd is starting the agent`, once pmd has been down for the auto-disarm's run of probes; a paused
driven row reads `paused — Enter resumes it`. SPEC §4 ("The Dashboard") states it.

**Why** — the gallery's main screen contradicted itself: `pmd DOWN` above a preview promising pmd
was starting the agent.

**Evidence** — the existing preview test now covers pmd up, one down sample, a full down run and a
paused row; it fails with the streak rule, the cache key or the paused branch removed. An
independent review found the first cut flashed `r restarts it` in the seconds after `m` or `r`,
and named `r` for a paused row, where `r` refuses. A real pmtui on a scratch registry, staged with
no sibling `pmd`, read `pmd is starting the agent` for ~10s and then `pmd is not running — r
restarts it`. The
gallery at 80x24 and 100x28 draws the whole message; the first wording was cut at 100.

**Follow-ups** — none. The long Message composer wraps one row with a leading space (` than one
caret.` in the gallery's `message-long`): `ratatui-textarea` 0.9.2's `wrap_word_chunks` moves the
space after a word that exactly fills a row onto the next row, since its row ranges must be
contiguous for the caret. Cosmetic, library-side, and left alone.
<!-- SECTION:FINAL_SUMMARY:END -->
