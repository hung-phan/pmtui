---
id: TASK-97
title: >-
  2026-12-10 — a far-created session is selected; far folder completion on the
  real devbox
status: Done
assignee: []
created_date: '2027-01-02T11:02:35Z'
labels:
  - journal
dependencies: []
ordinal: 97000
workflow_history:
  - at: '2027-01-02T11:02:36Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `App::select_when_listed` is set by `submit_remote_create`. `refresh` selects that row once a
  poll lists it, and `select_project_index` drops it.
- SPEC and GUIDE now say the new session is selected.

**Why** — after `n` on another host, the cursor stayed on the old row.

**Evidence**
- Three new tests in `tests/remote_create.rs`. The first fails with the assignment removed. The
  third, for an open prompt, fails with the guard removed.
- An independent review found that the jump moved the cursor under an open answer overlay, which
  lost the typed answer. The fix keeps it waiting while any prompt is open.
- fmt, clippy, `cargo test`, `cargo audit`, install and repo-contract scripts pass. NOT run here:
  coverage (this laptop's numbers are not CI's) and the ignored real-tmux suite; CI runs both.
- Real binary against a stub-ssh second fleet: an Autopilot create on the far host selected
  `newproj` and its preview.
- 0.3.18 on the REAL devbox, with the installed laptop pmtui and a scratch registry: `~/` listed
  the devbox's own home folders, `~/ne` completed to `~/neovim/`, and `→` listed its children.
  Nothing was created there.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
