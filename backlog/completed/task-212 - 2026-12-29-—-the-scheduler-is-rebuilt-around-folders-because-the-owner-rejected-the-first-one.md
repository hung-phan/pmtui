---
id: TASK-212
title: >-
  2026-12-29 — the scheduler is rebuilt around folders, because the owner
  rejected the first one
status: Done
assignee: []
created_date: '2027-01-02T11:04:31Z'
labels:
  - journal
dependencies: []
ordinal: 212000
workflow_history:
  - at: '2027-01-02T11:04:32Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a scheduled task is `ScheduleEntry { id, folder, at_sod, task, enabled }` and
needs no session. `src/scheduler.rs` holds the record and the paths, `src/scheduler/fire.rs` is
pmd's sweep, the broker claims from a directory no row owns, and the `3 Scheduler` tab is a task
list with create, edit, delete and on/off. The per-session schedule is removed, not kept beside it.

**Why** — the owner installed the merged build and tested tab `3`: *"i try the tap 3, but it looks
ugly. also why do it starts with other session directly? I shouldn't see those info since i haven't
do any scheduling. i should go there and see a scene where i can create new scheduling task in a
folder."* They saw three rows of em-dashes, an empty Task column, every row reading
`needs Autopilot (m)`, and 22 blank lines. The model was the defect: a schedule could exist only on
a session that already existed and was on Autopilot, so the tab had to list every session to have
anything to hang a time on. `SpawnArgs.dir` already named a child's directory, which is why the
rewrite cost one new module rather than a second system.
→ `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings` (no issues) and `cargo test` (3319 passed, 0 failed).
Every new test was mutation-checked by reverting its guard and recording the failing assertion; the
tab's 15 checks were each run on a copy of the tree. The tab was rendered under real tmux at 80, 100
and 120 columns, empty and with three entries, and the captures are in the branch's review.

Three defects were caught by the agents' own reports rather than by a test, and all three are fixed
here:

- **A folder authorised itself.** A scheduled request is confined by its own `dir`, because it has
  no parent row to sit inside, and the broker never checked it against the human's file. A job runs
  as the same user and can write the request directory, so one dropped file would have started an
  agent in ANY existing directory. `scheduler::allowed_folders` is now the authority and a folder
  nobody enabled is refused with `invalid_argument`.
- **pmd never started.** It is started only for rows on Autopilot, and an entry has no row, so a
  fleet of scheduled tasks and nothing else opened on `pmd DOWN` and stayed silent for ever.
- **Two of my own mutations survived the first test round**, both the test's fault: an early return
  hid the sweep's `enabled` filter, and the lease test stamped the day first so the latch answered
  `Idle` and a sweep with no lock looked just as quiet.

NOT run yet at the time of writing: `tests/coverage_test.sh` and the ignored real-tmux leg.

**Follow-ups** — nothing starts a broker, so a task publishes and waits. The owner chose a draining
broker that exits when there is nothing left to broker, which is not built yet. The tab reloads on
open and after its own writes, so a second dashboard's edits appear when the tab is reopened.
<!-- SECTION:FINAL_SUMMARY:END -->
