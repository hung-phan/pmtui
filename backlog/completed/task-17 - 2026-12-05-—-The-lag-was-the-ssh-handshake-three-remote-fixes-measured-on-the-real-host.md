---
id: TASK-17
title: >-
  2026-12-05 — The lag was the ssh handshake; three remote fixes measured on the
  real host
status: Done
assignee: []
created_date: '2027-01-02T11:01:15Z'
labels:
  - journal
dependencies: []
ordinal: 17000
workflow_history:
  - at: '2027-01-02T11:01:16Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `host::multiplex` puts `ControlMaster=auto` + `ControlPath=<dir>/%C` + `ControlPersist=300` on
  EVERY ssh form, attach included. `POLL_INTERVAL` 5s → 2s, `PREVIEW_TTL` 4s → 700ms followed.
- `reflow_line_cols` wraps a remote pane's rows instead of truncating them. The far window is
  sized by ITS dashboard, so we cannot fit it the way we fit a local one.
- `restore_tui` resets the modes pmtui does not own, and `with_terminal_handoff` arms
  `took_the_terminal` so the run loop clears once more before the next draw.

**Why** — a human reported three symptoms that turned out to have three different causes: a laggy
preview, weird characters, and a dashboard left unusable after Ctrl+Q from a remote attach.

**Evidence** — all three measured against the real dev desktop.

| | before | after |
|---|---|---|
| `ssh … true` | 1.86s (3 runs) | 0.10s (3 runs) |
| far pane width vs preview | 184 cols into 95, truncated | wrapped, nothing lost |
| Ctrl+Q return | characters dropped, stale cells | clean frame, `0`/`1` still route |

The `paused [S]` row seen after Ctrl+Q was corruption: the host reported
`enabled=true, autopilot, needs you` at that moment. Suites: lib 1241/0, bin 1289/0, clippy 0.

**Follow-ups** — a long-lived `pmtui` on the far side over one ssh pipe is still the better end
state (no per-call cost at all, and it could PUSH changes); multiplexing was chosen first because
it is ~20 lines for 18x. Reflow costs vertical room: a 184-column rule becomes two rows. `r` and
`f` still refuse on a remote row.

---
<!-- SECTION:FINAL_SUMMARY:END -->
