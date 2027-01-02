---
id: TASK-76
title: 2026-12-09 — a capture bound I raised, measured properly, and reverted
status: Done
assignee: []
created_date: '2027-01-02T11:02:14Z'
labels:
  - journal
dependencies: []
ordinal: 76000
workflow_history:
  - at: '2027-01-02T11:02:15Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — nothing in the product. `capture` keeps `SSH_ANSWER_MAX`. A derived
`CAPTURE_ANSWER_MAX` of 8.8 MiB was written, tested, reviewed and REVERTED; what landed is the
measurement, four backlog rows and a `docs/decisions.md` entry recording why not.

**Why I built it** — a row said a legitimate wide pane could exceed the 4 MiB bound and then read
as permanently `Unreachable`. My own measurement seemed to confirm it: ~45 bytes a cell, so 466
columns reaches the bound.

**Why it was wrong** — I measured a pathological fill and called it realistic, which is the exact
thing I had asked the reviewer to attack. Real panes: htop 1.08, nvim with syntax 0.82, pmtui
itself 1.55, `git log -p` 0.28, `ls --color` 0.31 bytes a cell. A realistic 1024-column, 50-row
pane is ~397 KB — **under 10% of the bound it was supposed to exceed**. Full-screen TUIs use the
alternate screen, so only `pane_height` lines come back at all.

Three more things, each of which alone would have sunk it:

- **My 45 was misattributed.** It came from a fill that also flipped bold/italic/underline/reverse/
  strikethrough per cell. Plain fg+bg truecolor — what my comment claimed — is 36.46. Nor was 45 a
  worst case: with underline colour and dim/blink/overline it is 68.12, so 8.8 MiB would still have
  refused a 541-column pane. The change moved a threshold; its entry claimed it removed the class.
- **The derivation was arithmetically wrong.** `capture_argv` passes `-S -{lines}` with no `-E`, so
  tmux returns `PREVIEW_LINES + pane_height` lines. A 1024x50 pane measured 9,324,250 bytes and
  would still have been refused by the 9,216,000 bound — `CAPTURE_MAX_COLS = 1024` did not deliver
  1024 columns, and my compile-time asserts could not catch it because they encoded the same
  missing term.
- **The cost is not transient, which my entry assumed.** The `previews` map has NO eviction, so
  every capture is held for process life (ten visited remote rows: ~42 MB, would have been ~92 MB),
  and `pane_window` re-parses the WHOLE capture every frame on the UI thread — 26.5 ms and ~10 MB
  of spans for a 9.3 MB capture, against 31 µs for a realistic one.

**What the session gained instead** — four rows that are real: `Unreachable` cannot say "too large
to read" (the second clause of the original row, never done, and the row had been deleted anyway);
the preview map never evicts; the render path re-parses per frame; and the UI gallery cannot run
below ~80 columns, which is every size its own skill names for boundary review. Measured
thresholds, not guesses, in each.

**Evidence** — the per-cell figures are from real panes on a private tmux server. The reverted
tree is `main` plus docs only; the full suite was green both with and without the change.

**Follow-ups** — 9 rows.

---
<!-- SECTION:FINAL_SUMMARY:END -->
