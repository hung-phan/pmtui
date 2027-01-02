---
id: TASK-218
title: 2026-12-30 — a scheduled task runs with no dashboard open
status: Done
assignee: []
created_date: '2027-01-02T11:04:37Z'
labels:
  - journal
dependencies: []
ordinal: 218000
workflow_history:
  - at: '2027-01-02T11:04:38Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui broker --drain` stops once it owes the registry nothing, and stops at
once when another process holds the broker lease. pmd starts one whenever scheduled work is
outstanding, at most once in 60s, detached in its own process group so it survives pmd stopping or
self-exec'ing. The test both ask is the new `spawn::debt`, in the library because pmd is not a
broker and must not carry a second definition of "finished". `--drain` is refused on the dashboard
rather than silently ignored.

**Why** — pmd published a request and nothing claimed it, so a due task simply did not run unless a
dashboard happened to be open. The owner asked for the draining shape.
→ `docs/decisions.md`, "a headless broker drains, and absence has to be proven".

**Evidence** — `cargo test` 3445 passed 0 failed; fmt, clippy, contract, install and audit clean;
coverage from wiped profiles green; the real-tmux leg including the new end-to-end test. Ten
mutation checks, each killed by a named test; the full table is in the PR. The condition correction
has its own test over eight receipt states, because the subagent's five tests all passed under BOTH
the wrong condition and the right one — a request with no receipt is outstanding either way.

THE COVERAGE GATE FOUND MORE THAN THE TESTS DID, three times over, and each was a real gap. (1)
`drain_command` is compiled into the SHIPPED pmd, and a binary's test harness is a separate
compilation, so ten green unit tests covered none of what runs — fixed by the end-to-end test,
which is now a third aggregated profile in `tests/coverage_test.sh`, with the lesson in `AGENTS.md`.
(2) `reconcile` was generic over its two closures, so every caller minted a copy and the production
instantiation read as dead; it takes `&dyn Fn` now. (3) Two inline closures on a two-function file
were worth 25% each, so they are named methods; `reap` is a loop rather than `retain_mut`, because
a closure handed to a std generic reports zero executions while its lines read as covered.

**Follow-ups** — `d` still waits while a scheduled job RUNS, because the lease is held for a
process life; draining frees the idle case only. A cooperative hand-over needs a registry-scoped
signal and is a `docs/review-backlog.md` row. Also recorded there: a flake in
`schedule_cli::tests::a_held_write_lease_asks_again_and_writes_nothing`, which failed 1 of 19
whole-suite runs and 0 of 40 runs of its own group — load-dependent, and older than this change.
<!-- SECTION:FINAL_SUMMARY:END -->
