---
id: TASK-87
title: 2026-12-09 — A status line names a session by the name the screen shows
status: Done
assignee: []
created_date: '2027-01-02T11:02:25Z'
labels:
  - journal
dependencies: []
ordinal: 87000
workflow_history:
  - at: '2027-01-02T11:02:26Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/app/naming.rs` adds `App::shown_name` and `lead_with_name`.
About 110 status-line sites across `lifecycle`, `pmd`, `prompts`, `rename`, `switching`,
`enter`, `autopilot`, `sending`, `remote_ops`, `refresh`, `spawn_phases`, `spawn_harvest` and
`main.rs` now use them. "Gone from the list" lines, stop ids, branch names and receipt text
that also reaches a spawn receipt's JSON keep the id. `docs/SPEC.md` (Status Log) and
`AGENTS.md` state the rule.

**Why** — selecting `Release Gate` printed `selected needs-review`. Found by using the 100x28
gallery; the human chose "every dashboard status line, ids kept in CLI and JSON".

**Evidence** — the conversion was split across four worktree agents by file, then cherry-picked.
31 new tests in `src/bin/pmtui/tests/naming*.rs`, each on a row whose label differs from its id,
asserting the label is present AND the id absent; each group showed red-on-revert on at least one
site. `cargo test --locked` 0 failed (1543 bin tests), clippy and fmt clean. Real binary under
tmux on a renamed row: the switcher said `selected Release Gate`, `p` said `Release Gate paused`,
`p` again `Release Gate is already paused`.

A devbox review then found what the split could not see: the ignored suite RED on three
acceptance tests waiting for old wording (`spawn.rs`, `session_switcher.rs`, `ui_gallery.rs`'s
`select_session`); refusal strings from `start_refusal` and `fork_refusal` bypassing the rename;
the `v` overlay (`decisions.rs`) and `created {id}` (`create.rs`) never converted; three helpers
taking a name through a parameter still called `id`; and `lifecycle.rs` deciding "gone" by a
string tail match. All fixed: the tail match is deleted, because `shown_name` already falls back to
the id once a row is off the screen. `spawn.rs`'s `card_shows` now skips the bottom row, since the
status line says `from <parent label>` too and could otherwise meet the lineage assertion. Four
more tests, each red-on-revert on its own file; 1547 bin tests, 0 failed.

**Follow-ups** — `restart_agent`'s lines and `fetch_remote_audit`'s detail are converted but have
no test of their own.
<!-- SECTION:FINAL_SUMMARY:END -->
