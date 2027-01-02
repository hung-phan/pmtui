---
id: TASK-71
title: >-
  2026-12-09 — a worker-authored file, read like one; and a dial clamped before
  it is pinned
status: Done
assignee: []
created_date: '2027-01-02T11:02:09Z'
labels:
  - journal
dependencies: []
ordinal: 71000
workflow_history:
  - at: '2027-01-02T11:02:10Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `observe_marker` requires a regular file and reads at most `MARKER_MAX_BYTES`
(64 KiB); `control.json`'s `human_cadence_s` is clamped before `retime` pins it; and
`session_ops::send_message` reads the session's real dial from its own `config.json`, with a
refusal on a row nothing will start moving to the 1 family. Three more backlog rows ticked.

**Why** — `needs-you.json` is WORKER-authored, exactly like `checkpoint.json`, which has had both
guards by name all along. A FIFO in its place makes `read_to_end` block for ever and pmd stops
sweeping every session it drives — one session's file, the whole daemon. The cadence is about who
wins: `retime` pins what it is handed and a pinned cadence outranks the agent's own proposal, so a
one-second value was a permanent nudge storm with no way back. And `driven` was a constant `false`
(`pmd_drives_row(mode, None)` never says yes), so this surface asked the pane the wrong question
and told every caller to retry for ever.

**Evidence** — five tests, each red on revert: the cadence one fails with `left: Some(1)`. The
non-regular-file test uses a DIRECTORY rather than a FIFO, so a future regression cannot hang the
suite. 1316 lib + 1497 bin, clippy `-D warnings`, fmt. NOT yet run: real-tmux and the coverage
gate, which CI does on the PR.

**Then a review found the FIFO hang untouched.** `O_RDONLY` on a named pipe blocks in the OPEN,
before any `is_file` check — measured here: `timeout 2 head -c1 fifo` exits 124. The fix is
`state::open_unblocking`, hoisted out of `checkpoint.rs` (which had it) and now shared, applied to
all THREE readers of the marker: the sweep, its 500 ms fast path, and `parse_report`, which is the
DASHBOARD's reader, so a FIFO could hang a frame and not only the daemon. The same review found
that `driven` still ignored `enabled`, so a PAUSED Autopilot row answered ask-again for ever, and
that my new mapping disagreed with `message_cli`'s — `send::refusal_is_terminal` is now the one
predicate both call.

**Follow-ups** — 12 backlog rows left: 5 risk, 4 quality, 3 nit. Two of the five are render-side
(`wrap_clamped` counting chars where its callers pass columns, the switcher not truncating an id
before its host chip); the other three are `remote/fleet.rs`'s own read bound,
`job_engine/drive.rs`'s report-debt clock not pausing for an attached human, and
`advise/preflight.rs`'s acronym boundary. An earlier version of this line said "the three risks
left are render-side", which was wrong and copied from the entry below it.
<!-- SECTION:FINAL_SUMMARY:END -->
