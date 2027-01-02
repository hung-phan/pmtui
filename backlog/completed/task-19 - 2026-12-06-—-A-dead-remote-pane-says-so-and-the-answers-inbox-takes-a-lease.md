---
id: TASK-19
title: 2026-12-06 — A dead remote pane says so, and the answers inbox takes a lease
status: Done
assignee: []
created_date: '2027-01-02T11:01:17Z'
labels:
  - journal
dependencies: []
ordinal: 19000
workflow_history:
  - at: '2027-01-02T11:01:18Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — two of the independent review's open findings.

- A REMOTE ROW WHOSE PANE IS GONE no longer promises a load that never comes. The background
  fetch keeps its last text on a failed capture (deliberately: a pane that could not be read has
  not gone blank), so a row with nothing to keep sat on "loading from the host…" for as long as it
  stayed selected. `render_preview` now reads the listing's own `live` flag and says
  "no agent running there — press Enter to resume it, or attach".
- `answers.json` is written under a write lease (`state::try_append_answer`), and a contended
  inbox is the retryable family. `lease::registry_write_lock_path` is renamed `write_lock_path`,
  since the registry is no longer the only file with two writer processes.
- `config.json` and `control.json` are left unleased on purpose; `docs/decisions.md` records the
  measurement that chose that.

**Why** — the reviewer's D5 and D7. D5 is not hypothetical on the user's own fleet: `pmtui message
--list --json` on the devbox reports `blackbolt`, `agent-manager`, `agent-manager-2` and others
with `"enabled": false, "live": false`, while `tmux -L pmd list-sessions` there shows only
`pm-prototypes-4ec0c3a9` — so nine of ten remote rows were in exactly the state that rendered
"loading" forever. D7 is the lost update `Registry::update` exists to prevent, on a file that
carries a human's typed prose and loses it invisibly.

**Evidence** — three new tests, each against the real thing rather than a mock: a listing with
`"live": false` renders the dead-pane line and NOT "loading" (`remote_gates.rs`), a live row still
says loading until its capture lands, and a really-held `flock` on the inbox makes `session_ops::
answer` refuse retryably while writing nothing (`session_ops.rs`, mirroring the registry's own
contention test). Full local suite green: lib 1243/0, bin 1302/0 before these, clippy clean.

**Follow-ups** — the Ctrl+Q repaint is still unattributed: multiplexing and the post-handoff
repaint shipped in one commit, so the clean frame I observed cannot be assigned to either, and the
reviewer's alternative lead (a `ControlPersist` master left in pmtui's process group without
`setsid`) is untested. `r` (restart) and `f` (fork) still refuse on a remote row.

---
<!-- SECTION:FINAL_SUMMARY:END -->
