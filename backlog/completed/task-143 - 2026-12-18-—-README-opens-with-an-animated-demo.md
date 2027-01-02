---
id: TASK-143
title: 2026-12-18 — README opens with an animated demo
status: Done
assignee: []
created_date: '2027-01-02T11:03:21Z'
labels:
  - journal
dependencies: []
ordinal: 143000
workflow_history:
  - at: '2027-01-02T11:03:22Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/demo.gif` (30 s, 748 KB, 1200 px wide) replaces the static Sessions
screenshot at the top of `README.md`. The frames are real `pmtui` renders at 120x32 from scratch
state and inert shell panes, turned into PNGs with `scripts/ansi-frame-to-png.py` and joined with
ffmpeg. The story: move the selection, answer a Needs You decision with `s`, see the session run
again, then the Tasks board and `?` help. No recording test or script is kept.

**Why** — a visitor can see what pmtui does before they read any text.

**Evidence** — the GIF frames were read as images to check that they are legible.
`bash tests/repo_contract_test.sh` and `cargo test --lib` pass.

**Follow-ups** — `docs/Sessions.png` has no README link now. A UI change can make the GIF stale.
<!-- SECTION:FINAL_SUMMARY:END -->
