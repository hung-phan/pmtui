---
id: TASK-216
title: >-
  2026-12-30 — `^X^E` composes a scheduled task, and an empty `$VISUAL` stopped
  being an editor
status: Done
assignee: []
created_date: '2027-01-02T11:04:35Z'
labels:
  - journal
dependencies: []
ordinal: 216000
workflow_history:
  - at: '2027-01-02T11:04:36Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the Scheduler form's Task row hands off to `$VISUAL`/`$EDITOR` on `^E`, which is
what `^X^E` arrives as. `editor_command_from` now ignores an empty or blank variable.

**Why** — the owner asked for `^X^E` on the task. The chord was already the product's convention in
the `s` composer and the goal field; the Scheduler form wraps `CreateForm`, which has no chord
handling, so it never reached it.

**Evidence** — driven under real tmux with `EDITOR` set to a script that appends a line: the form
came back with the appended text in the Task field, Folder and Time untouched, and the status said
`task updated (2 lines joined into one)`. `^X^E` on the Folder row did nothing and its hint does not
offer it. Five mutations, each killed: removing the interception, dropping the Task-row gate,
dropping the flattening, clearing the field on a failed editor, and removing the hint.
`cargo test` 3419 passed, the same with the decider hidden, `cargo audit`, the contract and install
tests, and the ignored real-tmux leg 81 passed.

The handoff that was being ADDED found a bug in the four that already existed: a shell exporting
`VISUAL=` yielded `Some("")`, which out-ranked `$EDITOR` and the `vi` fallback, so every editor key
in the product failed with `could not launch editor ""`. Hit live, not by a test — the three tests
that existed covered both-set, editor-only and neither, never empty. Now covered, and the fix is
mutation-checked.

**Follow-ups** — `^X^E` works because `^X` is swallowed by the form's CONTROL guard rather than
because a prefix was built, so binding `^X` in this form would break it. Recorded in
`docs/decisions.md` rather than designed around.
<!-- SECTION:FINAL_SUMMARY:END -->
