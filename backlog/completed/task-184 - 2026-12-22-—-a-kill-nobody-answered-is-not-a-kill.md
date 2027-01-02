---
id: TASK-184
title: 2026-12-22 — a kill nobody answered is not a kill
status: Done
assignee: []
created_date: '2027-01-02T11:04:03Z'
labels:
  - journal
dependencies: []
ordinal: 184000
workflow_history:
  - at: '2027-01-02T11:04:04Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Driver::terminate` returns `Killed { Confirmed, AlreadyGone, Unconfirmed }`
instead of `Result<()>`, across nine driver impls. `session_ops::remove` refuses on `Err` and on
`!kill_is_settled` with a distinct message each. The harvest's cancel arm matches the variants
explicitly, so a new variant is a compile error rather than a silent `cancelled`. Two new backlog
rows record what this does NOT fix.

**Why** — `pmtui-codex` reproduced a data loss against `aedc818`, with the previous guard already in
place: it moved a live child's socket pathname with no replacement server, verified the pane alive,
and `session --remove --yes` still returned 0 and took the checkout and the row. `error connecting
to` is normalised to success for idempotence, so it never reached the `Err` guard.

**Evidence** — `cargo test` 1727 bin + 1388 lib + 38 + 18, 0 failed. `clippy --all-targets -D
warnings` 0. `fmt --check` clean. `repo_contract_test.sh` ok, `install_sh_test.sh` ok. The real-tmux
`terminate_separates_a_kill_from_an_absence_from_a_silence` drives all three variants off real
stderr; each of the three branches was mutated in turn and each failed exactly one named assertion.
Removing just the `!kill_is_settled` arm leaves the earlier guard's own test passing and fails
`remove_refuses_when_no_server_answered_the_kill`. NOT RUN: `coverage_test.sh` locally — its absolute
numbers are CI's, and CI's `tests` job covers it.

**Coverage caught a third untested arm, and the fake could not express it.** CI's `tests` job failed
at 94.9477% LINES on `spawn_harvest.rs` — the `Unconfirmed` cancel arm had no test. The local run
reproduced CI's figure to every digit, so this was verifiable here rather than only in CI. The first
attempt failed on "the kill was attempted": `FakePane::unanswered` also silences `observe_server`, so
`attest` never says `StillRunning` and the cancel path never reaches its kill. The state that needs
covering is a server that answers every observation and a kill that proves nothing, which is now
`FakePane::unconfirmed_terminate`. Mutating the arm to `CancelStep::Killed` fails the new test. Two
`terminate` arms real tmux cannot be made to emit — an absence naming another session, and a wording
in no arm at all — are covered through a stub `tmux` binary, since `TmuxDriver::tmux` is a public
field; three mutations, three distinct failing assertions.

**Follow-ups** — two recorded, not fixed. A live but EMPTY server answers `no current target`, which
names no session and so reaches `bail!`; `pmtui-codex` refused the add-a-substring fix, and the
identity-aware listing is what settles it. And six destructive callers (`fork_core.rs:523`,
`job_engine/fallback.rs:86`, `supervisor.rs`, `mod.rs`) still branch on `Err` alone. Substitution is
untouched: `reach_for_removal` still compares socket NAMES.
<!-- SECTION:FINAL_SUMMARY:END -->
