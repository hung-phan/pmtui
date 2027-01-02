---
id: TASK-203
title: >-
  2026-12-23 — the release pipeline, and what the owner's screenshot showed that
  the API did not
status: Done
assignee: []
created_date: '2027-01-02T11:04:22Z'
labels:
  - journal
dependencies: []
ordinal: 203000
workflow_history:
  - at: '2027-01-02T11:04:23Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `release.yml`'s two artifact pins: `upload-artifact` v4.6.2 -> v7.0.2 and
`download-artifact` v4.3.0 -> v8.0.2, both SHA-pinned with their tags.

**Why** — every darwin build warned that the old upload action targets Node.js 20 and is being
FORCED onto Node 24. The owner read that in the web UI; the API never showed it. When the forcing
ends, the upload breaks, every `build` leg's handoff to `release` breaks, and nothing publishes.
v6 is the release that moved to `runs.using: node24`; v7 and v8 are the matched pair that carries it
now.

**Checked, not assumed** — these are several majors apart and upload v4 was itself a breaking
redesign, so the inputs this workflow uses were read from each manifest AT THE PINNED SHA: `name`,
`path`, `if-no-files-found` on upload; `path`, `merge-multiple` on download; both `using: node24`.
download v8 also makes a digest mismatch an ERROR instead of a warning, which is kept deliberately —
a corrupted asset should fail the run rather than publish.

**What this does NOT fix, said plainly because it would be easy to present as progress** — v0.4.11
is tagged and still UNPUBLISHED. `build darwin/arm64` was cancelled three times, each at exactly
fifteen minutes with `steps=0`, which GitHub's own annotation attributes to macOS arm64 capacity.
A current upload action cannot publish when a build leg never receives a runner. The owner chose to
retry later rather than change runners, on the evidence that v0.4.10 published after one rerun on
this same label — so this is congestion, not an unsupported label, and my earlier guess otherwise
was wrong.

**Follow-ups** — the pins are verified by manifest inspection and NOT by use: only a real release
exercises upload and download together, so the next release is their first real test. The arm64
capacity row stays open with GitHub's annotations quoted in it. Backlog 9 -> 8.

---
<!-- SECTION:FINAL_SUMMARY:END -->
