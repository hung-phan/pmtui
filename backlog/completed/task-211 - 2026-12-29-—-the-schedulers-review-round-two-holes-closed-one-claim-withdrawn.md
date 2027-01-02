---
id: TASK-211
title: >-
  2026-12-29 — the scheduler's review round: two holes closed, one claim
  withdrawn
status: Done
assignee: []
created_date: '2027-01-02T11:04:30Z'
labels:
  - journal
dependencies: []
ordinal: 211000
workflow_history:
  - at: '2027-01-02T11:04:31Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — seven findings from `pmtui-codex`'s live review of the scheduler branch.

- `src/schedule.rs`: `due` is a high-water mark (`today <= fired_day`), not an equality test.
- `src/job_engine/appointment.rs`: `keep_appointment` refuses before stamping unless the config it
  just read says `Tier::Autopilot`.
- `src/bin/pmtui/session_ops.rs`: `remove` takes the spawn-broker lease itself for a job row and
  holds it across the removal. New `Broker::Held` / `Broker::Take` says whether the caller already
  holds it. `session_cli.rs` and `app/lifecycle.rs` pass it.
- `src/bin/pmtui/render/schedule.rs`: a disabled row reads `paused`, a staged spawn reads
  `starting…`, and a stamped day reads `day processed` in the muted colour instead of
  `fired today` in the live one. The spent-day test is `<=`, matching `schedule::due` — a second
  review pass measured `==` here reading `next 09:00` for a day `due` had already suppressed.
- `src/bin/pmtui/app/refresh.rs`: a host that brokers without a UI sends no terminal notification.
- `src/clock.rs`: the DST shortcut note said an hour out "for one day". The offset is cached for the
  process's life, so it is an hour out until restart.
- `docs/DESIGN.md`, `docs/INTERFACES.md`, `docs/SPEC.md`, `docs/GUIDE.md`: "the dashboard claims a
  request" is now "the broker claims a request", and GUIDE's new `3 Scheduler` section says in bold
  that a task runs only while BOTH `pmd` and a broker run.

**Why** — the review drove the branch over private sockets rather than reading it, and two of its
findings were reproductions, not opinions. It fired days 1 and 2, moved the clock back to day 1 and
got a second request for a spent day. It drove a tick whose freshly read config said Standard and
got a published request for a row the human had taken off Autopilot.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings` (no issues), `cargo test` (3294 passed, 0 failed),
`cargo test` again with the decider hidden from `PATH` (0 failed), `cargo audit` (5 allowed
warnings, all pre-existing), `tests/repo_contract_test.sh` ok, `tests/install_sh_test.sh` ok,
`tests/coverage_test.sh` (every production file at or above 95% for regions, functions and lines),
and the ignored real-tmux suite. Every new test was mutation-checked by reverting its fix and
recording which assertion failed; the three removal tests each fail for their own arm and no other.

`pmtui-codex` then ran a SECOND live pass over the fixes, with its own scratch control, separate
real `pmtui broker` and `pmtui session --remove` processes, and a clock it moved. It could not break
the latch (days 1/2/1/2 republished nothing), the tier guard, the removal gate (exit 1 on a held
lock, exit 3 on an unopenable one, the job row intact both times), the notifier guard or the clock
note. It found the view's `==`, which is fixed here, and three overstatements in the new GUIDE
section, also fixed: the two processes need not overlap, the daily limit bounds publication rather
than execution, and a standby broker blocks no removal because it holds no lock. Its two remaining
findings are by inspection only and are recorded in `docs/review-backlog.md` under "found by
inspection, not reproduced".

**Follow-ups** — nothing starts a broker, so a schedule set from the dashboard and then closed still
publishes and waits. The obvious fix, pmd running `pmtui broker` as a child, costs the dashboard's
`d` on a job row: a broker holds the lock for its whole life, and that key is refused while another
process holds it. It needs a decision, not an implementation. This closes the `fired today`
follow-up recorded under "the dashboard creates and shows daily appointments" (2026-12-29).
<!-- SECTION:FINAL_SUMMARY:END -->
