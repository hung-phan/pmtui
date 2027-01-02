---
id: decision-108
title: >-
  A pane capture keeps the listing's bound — measured, after a change that was
  reverted (2026-12-09)
date: '2027-01-02T10:55:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `capture` keeps reading up to `SSH_ANSWER_MAX` (4 MiB). A derived
  `CAPTURE_ANSWER_MAX` of 8.8 MiB was written, reviewed, and REVERTED.
- **Evidence that the premise was wrong** — the row behind the change said a legitimate wide pane
  could exceed 4 MiB, and my own measurement seemed to confirm it at ~45 bytes a cell. Review
  measured REAL panes: htop 1.08, nvim with syntax 0.82, pmtui itself 1.55, `git log -p` 0.28,
  `ls --color` 0.31 bytes per cell. A realistic 1024-column, 50-row pane is about 397 KB — **9.5%
  of the bound it was supposed to exceed**. Full-screen TUIs use the alternate screen, so
  `history_size` is 0 and only `pane_height` lines come back at all. "466 columns reaches the
  bound, which is a wide monitor rather than an attack" was false for any realistic content.
- **AND MY OWN NUMBER WAS MISATTRIBUTED.** 45 bytes a cell came from a fill that also flipped
  bold/italic/underline/reverse/strikethrough every cell. Plain fg+bg truecolor — what the comment
  claimed — is 36.46, reproducible to ±0.05 from 100 to 1024 columns. Nor was 45 a worst case:
  adding underline COLOUR (`58;2`) plus dim/blink/invisible/overline reaches 68.12, so the 8.8 MiB
  bound would still have refused a 541-column pane. The change moved a threshold and did not remove
  the failure class, which is not what its entry claimed.
- **Rejected, therefore** — raising the bound at all. The one content that genuinely costs ~36
  bytes a cell is per-cell-truecolor IMAGE output (chafa-style half-block rendering). That is a real
  case but a narrow one, and raising the bound is the wrong price for it: the `previews` map has NO
  EVICTION, so every capture is held for process life (ten visited remote rows would have gone from
  ~42 MB resident to ~92 MB), and `pane_window` runs `styled_lines` over the WHOLE capture every
  frame on the UI thread — measured at 26.5 ms and ~10 MB of spans for a 9.3 MB capture, against
  31 µs for a realistic one. Doubling the bound doubles a cost that is already ~10x the buffer.
- **And the derivation was arithmetically wrong** — `capture_argv` passes `-S -{lines}` with no
  `-E`, so tmux returns `PREVIEW_LINES + pane_height` lines, not `PREVIEW_LINES`. A 1024x50 pane at
  plain truecolor measured 9,324,250 bytes and would have been refused by the 9,216,000 bound, so
  `CAPTURE_MAX_COLS = 1024` did not deliver 1024 columns — and the compile-time asserts could not
  catch it, because they encoded the same missing term.
- **Consequence** — the honest open items are NOT the bound. They are that `Capture::Unreachable`
  is indistinguishable on screen from a host that is down (the second clause of the original row,
  never addressed), that the preview map never evicts, and that the render path re-parses the whole
  capture per frame. `docs/review-backlog.md` carries all three.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

