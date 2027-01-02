---
id: decision-78
title: The step and job transcript is tailed, not re-rendered whole (2026-12-09)
date: '2027-01-02T10:55:25Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `render_transcript_tail(&raw, tail_h)` walks `raw.lines().rev()` and renders only
  what the window can hold, instead of `render_transcript` materialising one `String` per line of
  the entire file on every frame.
- **Evidence** — `preview_log_lines` is called unconditionally from `render_preview` on every draw
  and the `PREVIEW_CAPTURE_TTL` cache covers only the log_src SELECTION, not this arm. Output is
  byte-identical, which is the point and also the limit: NO test at the call site can be red on
  revert, so the change is pinned by an equivalence test over every window size, and the call-site
  test says in its own doc that it is characterization.
- **Rejected** — the row's prescribed "cheap emptiness test on `raw`" for the probe. A log of
  nothing but `system` events renders EMPTY, and a bytes-only test would call that a transcript and
  draw a dash over the honest placeholder. The probe asks for one RENDERED line instead.
- **Consequence** — a log whose whole render is empty is still scanned in full by that probe, so
  the row's "twice per frame" cost survives in that one case. It is bounded in practice: the scan
  starts at the END and stops at the first rendering line, so only an all-empty log pays, and an
  all-empty log is a young and small one.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

