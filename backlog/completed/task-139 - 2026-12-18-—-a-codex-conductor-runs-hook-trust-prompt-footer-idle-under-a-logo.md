---
id: TASK-139
title: >-
  2026-12-18 — a codex conductor runs: hook-trust prompt, footer, idle under a
  logo
status: Done
assignee: []
created_date: '2027-01-02T11:03:17Z'
labels:
  - journal
dependencies: []
ordinal: 139000
workflow_history:
  - at: '2027-01-02T11:03:18Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/tmux/dialog.rs`: the "Hooks need review" anchor and codex footers as block
boundaries; `src/tmux/activity.rs`: Braille is no longer a busy signal; busy comes from the engine's interrupt
footer or claude's spinner line. Tests: the live hooks screen, and codex's busy footer vs its bare
composer.

**Why** — the first codex conductor (codex 0.179) stalled twice: on an unrecognised hook-trust
prompt shown as `monitoring`, then on an idle prompt read Busy because of the Braille logo.

**Evidence** — `cargo test --lib tmux` 214/214; live: after the fix pmd nudged the codex conductor
and it dispatched both children (see the PR for their outcome).

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
