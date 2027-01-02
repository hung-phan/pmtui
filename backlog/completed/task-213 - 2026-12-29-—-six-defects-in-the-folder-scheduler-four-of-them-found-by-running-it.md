---
id: TASK-213
title: >-
  2026-12-29 — six defects in the folder scheduler, four of them found by
  running it
status: Done
assignee: []
created_date: '2027-01-02T11:04:32Z'
labels:
  - journal
dependencies: []
ordinal: 213000
workflow_history:
  - at: '2027-01-02T11:04:33Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui-codex` reviewed the rebuilt scheduler live, with real processes and its own
clocks, and found six defects. All six are fixed.

1. **A scheduled-only fleet exited and never fired again.** pmd decides whether to keep running from
   session ROWS, and an entry is not a row. Codex ran real pmd instances with zero rows and private
   registries and advanced only their test clock by 301s: enabled, last-disabled and last-deleted all
   exited 0 with "nothing to drive for 300s". `keep_schedules` now reports how many entries are ON,
   counted BEFORE the lock so a sweep that loses the race keeps the same reason to stay, and that
   outranks both exits.
2. **A finished job's result was lost.** With the receipt at `Ready`, codex made the receipt
   directory unavailable and let the child finish: the broker removed the row and left the receipt
   falsely `Ready`. A lookup error now keeps the row and the result and retries. Fixing it turned up
   a SECOND path to the same loss that the trace had not named: `job_terminal_answer` read a lookup
   error as "not answered yet" and a second lookup then chose the destination, so a fault clearing
   between the two could overwrite a final receipt. One lookup up front closes both.
3. **Every v0.4.12 ledger failed to load.** `AgentLoopState` is `deny_unknown_fields`, so deleting
   the per-session `schedule_fired_day` made the shipped build's own files fail with "unknown field".
   The field is back as a tombstone: read, never written, gone on the first rewrite.
4. **Folder authorisation was a union checked at staging.** The reader erased the entry id, so a
   request could borrow the folder of a DIFFERENT enabled entry, nothing confirmed the kind was a
   job, and the launch happened later with no re-check. A scheduled request is now matched against
   the ONE entry its id names, at staging and again before launch, with the id taken from the
   directory that owns the request rather than the request body.
5. **A second dashboard's edit was overwritten.** Two `App` instances on one file: A saved new task
   text and B's TIME-ONLY save put the old text back. The write lease serialises writes and cannot
   stop a stale form assigning all three fields, so a save now writes only the fields that differ
   from what the form opened with. Found alongside it: a lock that could not be OPENED proceeded
   unlocked, which is the one outcome that loses an edit silently. It now fails closed.
6. **The mid-sweep edit window had no stated rule.** pmd reads the task list, then takes the state
   lock, and an edit saved in between still publishes the old text. The read is the commit point, and
   a save is not live revocation. A re-read under pmd's lock would only NARROW the window, because
   pmtui saves under the schedules file's own lock and not pmd's. The folder IS live, because the
   broker re-checks it.

**Why** — the first pass shipped with two data-loss bugs and an upgrade break. A unit suite cannot
find any of them: each needed real processes, a clock, or an induced storage fault.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings` (no issues), `cargo test` (3349 passed, 0 failed),
`cargo audit`, `tests/repo_contract_test.sh`, `tests/install_sh_test.sh`, `tests/coverage_test.sh`
and the ignored real-tmux leg. Every fix is mutation-checked. Two mutation checks had to be re-run in
an ISOLATED worktree, because concurrent edits in the shared tree broke the build mid-check and a
compile error is not a failing test.

**Follow-ups** — three gaps are recorded in `docs/review-backlog.md` under "scheduled tasks: what a
job is NOT checked against": a retimed entry still launches, the task text is not compared, and a
destination directory replaced by an EMPTY READABLE one still retires the row. None is a security
boundary; a same-user job can write `schedules.json`, so the whole check is defence in depth.
<!-- SECTION:FINAL_SUMMARY:END -->
