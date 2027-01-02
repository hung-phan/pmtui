---
id: TASK-230
title: 2026-12-30 — EDITOR="code --wait" works, in all five hand-offs
status: Done
assignee: []
created_date: '2027-01-02T11:04:50Z'
labels:
  - journal
dependencies: []
ordinal: 230000
workflow_history:
  - at: '2027-01-02T11:04:51Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `editor_argv_for` parses the editor setting with POSIX quoting and appends the
temp path as one literal word; one `spawn_editor` replaces the three hand-offs that each built their
own `Command`. New dependency: `shell-words` (MIT/Apache-2.0, no transitive deps).

**Why** — the whole variable was the program name, so every hand-off was dead for an editor with a
flag. My own proposed fix, `sh -c`, was refuted by codex RUNNING it: a quoted expansion is one argv
word, so it exits 127 too.

**Evidence** — `cargo test` green; both guards mutation-checked, and each kills only its own test.
Context7 has no entry for this crate, so its API was read from the vendored source. Full gates below.

**Follow-ups** — an unquoted path with spaces that names a real file is kept whole for
back-compatibility, which is the one narrow legacy case; a non-existent path is still split.
<!-- SECTION:FINAL_SUMMARY:END -->
