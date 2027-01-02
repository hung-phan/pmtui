---
id: TASK-251
title: 2026-12-31 — the same peer broke the fix
status: Done
assignee: []
created_date: '2027-01-02T11:05:11Z'
labels:
  - journal
dependencies: []
ordinal: 251000
workflow_history:
  - at: '2027-01-02T11:05:12Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-codex` re-ran against `f9b8363` and found the OR-rule fix wrong in the other direction, plus
two ways `Display` rewrote an expression into a different one.

- `date_matches` now ANDs the date pair when EITHER field is star-led, which is Vixie's actual
  rule. My abstain rule made `0 0 */2 * *` fire daily by discarding the step.
- `Display` returns the text it parsed. Rebuilding from the masks turned `*/7` in day-of-week into
  `0` and `*/31,4` into `*/3`, both selecting different days. Nothing in production ever called it.
- `PartialEq` is hand-written over the masks, so holding the text does not make two spellings of one
  rule unequal.
- The legacy day index's missing zone is documented as a bound rather than fixed: a zone change
  across the upgrade boundary can duplicate one firing, and the conservative alternative is the
  over-stamp that already lost two midnights.

AND A PROCESS NOTE WORTH MORE THAN THE FIXES. Three of my patch attempts this wake silently did
nothing, because a `python` string replace did not match text `cargo fmt` had reflowed — including
one that left a stale test passing while I believed I had replaced it, and one that made a mutation
probe report "not caught" when the mutation had never applied. Patch by line range, and assert the
match. → `docs/decisions.md`, "the cron date pair ANDs when either field is star-led, and Display
returns its own text".
<!-- SECTION:FINAL_SUMMARY:END -->
