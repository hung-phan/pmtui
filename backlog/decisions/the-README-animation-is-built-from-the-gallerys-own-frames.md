---
id: decision-349
title: the README animation is built from the gallery's own frames
date: '2027-01-02T11:00:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-02. The demo GIF had to gain the Scheduler, and the 2026-12-18 entry that made the first one
recorded "no recording test or script is kept" as a follow-up. So the frames now come from the UI
gallery, which is already in the mandatory ignored suite, and `scripts/demo-gif.py` joins them.

THE GALLERY VISITS THE SCHEDULER FIRST, before the Task board. Every later surface leaves a receipt
on the status line, and the Scheduler frame carried "restart cancelled" from the Task board's
cancelled Restart — which reads as a defect to anybody looking at a README animation. Moving the
visit ahead of `2` is the whole fix, and it cost nothing: the block ends by returning to Sessions,
which is where the Task board was entered from anyway.

PILLOW, NOT FFMPEG. ffmpeg is not installed on this devbox and the one thing it bought — a shared
palette through `palettegen` — is three lines of Pillow. THE SIZE IS ALL IN THE DITHERING: Pillow
dithers by default, and dither noise in flat terminal cells does not compress. Measured on the same
eight frames, 1366 KB dithered at 128 colours against 476 KB undithered at 64. A terminal theme has
a few dozen colours, so there was never anything for dithering to approximate.

AND THE PNG SCRIPT HAD NEVER RUN ON THIS MACHINE. `FONT_CANDIDATES` listed only Debian's
`/usr/share/fonts/truetype/...` paths, and Fedora and Amazon Linux put the same DejaVu faces under a
per-family directory — so the script exited with "no monospace font found" and nothing had noticed,
because the only image it ever made was committed from somewhere else.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

