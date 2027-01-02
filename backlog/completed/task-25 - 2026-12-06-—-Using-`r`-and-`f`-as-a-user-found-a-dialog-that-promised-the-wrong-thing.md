---
id: TASK-25
title: >-
  2026-12-06 — Using `r` and `f` as a user found a dialog that promised the
  wrong thing
status: Done
assignee: []
created_date: '2027-01-02T11:01:23Z'
labels:
  - journal
dependencies: []
ordinal: 25000
workflow_history:
  - at: '2027-01-02T11:01:24Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the restart confirmation now says what will happen to the selected row:
"Stops pmd … restarts pmd." only when pmd drives it, and "Ends the agent + chat panes and starts
the agent again." otherwise.

**Why** — found by driving the product, not by reading it. On a scratch fleet with a stub engine,
pressing `r` on a Standard row showed a dialog promising a pmd cycle over an action that never
touches pmd. The existing overlay test asserted `"Stops pmd"` against its own Standard fixture, so
a passing test was pinning the lie.

**Evidence** — the same session exercised the rest of both verbs as a user: `r` confirmed, ended
the pane and relaunched with `--resume <cid>` (the argv log shows the resume branch, and the
preview came back with the engine's banner); the status read "demo restarted and started it (Enter
attaches)". `f` on that live row refused honestly when the stub never reported an identity —
"could not capture its conversation (identity probe timed out); fork discarded" — and left the
source's row, conversation and pane untouched, which is the abandon path the acceptance test only
reaches through a simulated hook. A new test holds both dialog wordings against both tiers.

Also this round: CI's per-file coverage gate is GREEN on the branch. The last gap was one function
in `session_ops.rs`, closed by testing the two error paths nothing reached — a driven restart whose
wake request could not be written, and a pause whose autopilot dial could not be turned off.

**Follow-ups** — the four squash-merged branches are deleted locally; they still exist on origin,
which is the human's call to prune.

---
<!-- SECTION:FINAL_SUMMARY:END -->
