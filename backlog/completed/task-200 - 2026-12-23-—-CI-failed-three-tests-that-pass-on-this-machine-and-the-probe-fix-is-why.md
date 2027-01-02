---
id: TASK-200
title: >-
  2026-12-23 — CI failed three tests that pass on this machine, and the probe
  fix is why
status: Done
assignee: []
created_date: '2027-01-02T11:04:19Z'
labels:
  - journal
dependencies: []
ordinal: 200000
workflow_history:
  - at: '2027-01-02T11:04:20Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `set_decider_binary_available` now PINS its answer and the probe's fresh
re-check honours the pin; the one test that wants a real `PATH` walk clears it in one line.
`AGENTS.md` gained the command that would have caught this before CI.

**What happened** — PR #233 opened green on every local gate, including coverage and the real-tmux
suite, and CI's `tests` job failed three probe tests. The cause is the probe fix itself: a probe
re-checks the decider binary and deliberately BYPASSES the cache, so the fixture's
`advise_binary = Some(true)` stopped covering that path and `binary_on_path` walked the real `PATH`
for `claude`. This devbox has it at `~/.toolbox/bin`; CI does not. The probe was refused,
`latch_off` stamped a fresh `latched_at`, and all three assertions moved together.

**Reproduced before fixing, and verified after.** `PATH=/usr/bin:/bin cargo test --lib
job_engine::tests::fallback` reproduces exactly those three and no others. With the pin they pass,
and the WHOLE suite passes under the same restricted `PATH` — so no other test carried the same
hidden dependency.

**What it says about "mutation-verified".** Those three tests were reported as mutation-verified, and
they were. Mutation testing asks whether a test fails when the code is wrong; it does not ask whether
the test passes for the right REASON. These passed because of a binary on my machine. That is the
fourth test this session that looked like coverage it did not have, and the first one caught by CI
rather than by review or by my own mutation runs.

**Follow-ups** — the two smallest real backlog items are still queued: the probe-timeout bound
principle in `turn_end_hooks`, and passing cancel's first endpoint value through instead of looking
it up twice more.

---
<!-- SECTION:FINAL_SUMMARY:END -->
