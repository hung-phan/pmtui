---
id: TASK-77
title: 2026-12-09 — the UI gallery says which widths it supports
status: Done
assignee: []
created_date: '2027-01-02T11:02:15Z'
labels:
  - journal
dependencies: []
ordinal: 77000
workflow_history:
  - at: '2027-01-02T11:02:16Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `.agents/skills/pmtui-ui-testing/SKILL.md` states the harness's 78-column floor,
drops the boundary sizes below it from the command it recommends, and points at the manual
scratch-pmtui route for narrower review. No product code.

**Why** — the skill told a reader to run `--sizes 63x24,64x24,89x28,90x28,97x28,98x28` for boundary
review, and the harness fails below 78 columns, so it wrote NO captures for four of those six sizes.
A tool that produces nothing for exactly the widths a human asked to see is worse than one that
says it cannot.

**Evidence** — measured, not bracketed: 76 columns fails and 78 passes, at either height. 63x24,
64x24, 63x28, 72x28 and 76x28 fail; 78x28, 80x28, 98x28, 100x24 and 100x28 pass. It is a WIDTH
threshold and not the 100-column `KEYBAR_LABELS_W` one, which I had assumed first and measured
false. The skill's own prose tests (`plain_language.rs`) are green on the new text.

**The product is correct here.** The first failure is the card `Restart` chip, which a narrow card
sheds while the keybar still offers `r` key-only, so the action stays reachable and only the click
target goes. That is the shedding behaviour `AGENTS.md` describes.

**What is NOT done, with its scope** — making the harness run below 78 columns. It drives real keys
and asserts the text each surface shows, and there are about fourteen such stages, including four
overlay titles that `overlay_title` truncates and two keybar chips that shed. Each needs a decision
about the correct narrow rendering, which is the UI review work rather than test plumbing: I
conditioned the first stage and a second failed at once, which is how the scope was found. The row
records that so nobody starts it as a mechanical fix.

**Follow-ups** — 9 rows.

---
<!-- SECTION:FINAL_SUMMARY:END -->
