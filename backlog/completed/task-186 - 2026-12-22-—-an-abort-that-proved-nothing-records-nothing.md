---
id: TASK-186
title: 2026-12-22 — an abort that proved nothing records nothing
status: Done
assignee: []
created_date: '2027-01-02T11:04:05Z'
labels:
  - journal
dependencies: []
ordinal: 186000
workflow_history:
  - at: '2027-01-02T11:04:06Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `JobScheduler::abort` routes both kills through `settled_kill`, which refuses on
`Killed::Unconfirmed`. `FakeDriver::unconfirmed_terminate` arms an `Ok` kill that leaves the session
ALIVE. The five decider-consult reaps are unchanged, on purpose.

**Why** — `abort` exists to stop the agent editing and then records an end. On an unconfirmed kill it
recorded an end for a terminal that may still be running.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1732 + 1390 +
38 + 19, 0 failed, `repo_contract_test.sh` ok. Two mutations, both caught by
`abort_refuses_when_nothing_proved_the_loop_session_was_killed`. Read, not run: both `abort` callers
in `daemon/mod.rs` already handle `Err` conservatively, so the refusal strands nothing.

**Follow-ups** — five of the ten callers that backlog row names are still unguarded, deliberately:
they reap a decider consult, which leaks a pane rather than destroying work. Each wants its own
evidence.
<!-- SECTION:FINAL_SUMMARY:END -->
