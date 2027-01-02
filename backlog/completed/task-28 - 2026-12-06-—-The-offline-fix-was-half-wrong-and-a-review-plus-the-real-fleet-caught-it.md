---
id: TASK-28
title: >-
  2026-12-06 — The offline fix was half-wrong, and a review plus the real fleet
  caught it
status: Done
assignee: []
created_date: '2027-01-02T11:01:26Z'
labels:
  - journal
dependencies: []
ordinal: 28000
workflow_history:
  - at: '2027-01-02T11:01:27Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the first cut of the "terminal offline" fix routed four readers through
`terminal_known_gone`. Two of them needed the opposite reading, and an independent review found
both before they shipped:

- `fork_refusal` became "refuse unless positively idle". A remote row's `working` is `None` for
  every Standard row and every non-Monitoring run, so `f` was refused on nearly every remote row
  with "still working; fork once it is idle" — a message no human action clears. It now refuses
  only on `agent_working == Some(true)` and hands everything else to the host, which runs the real
  two-capture idle check under its own `input.lock`.
- `display::status_category` became "running unless positively idle", stamping the running glyph on
  every remote Standard row forever — including one whose pane died an hour ago, which AGENTS.md
  forbids by name ("the status glyph means working, not merely alive"). It now reads `Some(true)`
  only. That call site had no bug behind it: the reported row was on autopilot and never took that
  arm, so I had changed more than the symptom needed.

**Evidence** — measured on the real fleet both ways. Before: `f` on a paused remote row answered
"agent-manager-2: still working; fork once it is idle". After: the same keypress delegates, the
host answers with its own reason, and its failed fork discarded its staged row — the far listing
still shows ten sessions with no `*-fork` leftovers. Two new tests pin the `None` case the wire
actually sends, and the Board cue is now asserted in Board mode, where it is drawn; in Normal mode
the old assertion could never have failed.

Four more fixtures that hand-wrote `"live":true` now carry `false`. `docs/SPEC.md` says the offline
guarantee is about this machine only, and AGENTS.md carries the new invariant with the one exempt
reader named.

**Follow-ups** — two gaps recorded rather than fixed: an unselected remote row with a dead pane
still shows its host's last state, because only the preview's own capture knows and only for the
selected row; and `attached` cannot cross ssh, so the attach chip never appears for a remote row.

---
<!-- SECTION:FINAL_SUMMARY:END -->
