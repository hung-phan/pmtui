---
id: DRAFT-3
title: >-
  src/worker/tests/turn_end_hooks.rs:104 ·
  the_version_probe_reads_stdout_and_gives_up_on_fa
status: To Do
assignee: []
created_date: '2027-01-02T11:06:03Z'
labels:
  - review-finding
dependencies: []
ordinal: 302000
workflow_history:
  - at: '2027-01-02T11:06:04Z'
    status: To Do
  - at: '2027-01-02T11:37:16Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "observed, not yet diagnosed".

**`src/worker/tests/turn_end_hooks.rs:104` · `the_version_probe_reads_stdout_and_gives_up_on_failure_or_a_hang`** ·
  `flaked once under full-suite load, and the failing assertion was not captured`
  - **Claim** — this test failed once in `cargo test` on 2026-12-23 while a `cargo-llvm-cov` run was
    being torn down on the same machine, then passed in isolation and on an immediate re-run of the
    full suite. The change in the tree touched `drive.rs`, `doctor/checks.rs` and `keys.rs`, none of
    which this test reaches, so a real regression is not a candidate. It has four timed assertions
    and three of them share the SHORT 300 ms bound, including the absent-binary case at `:122` —
    which the comment at `:112-113` says uses the generous bound ("only the hang case uses the short
    bound"), so the comment and the code already disagree.
  - **HALF OF THIS ROW IS STALE (2026-12-23)** — the comment/code disagreement it describes is
    FIXED. The bounds are now named for what a timeout would MEAN at each assertion: `ok` and
    `fails` use 120s, `hangs` uses 300ms, and `absent` returns at `spawn` without consuming a bound
    at all (`turn_end_hooks.rs:130-149`). → `docs/progress.md`, "the two smallest real items".
  - **What is missing, and is ALL that is left** — WHICH assertion failed. The run was filtered to
    `^test result` lines, so the panic message was lost. Do not guess at the mechanism from the
    bound alone. This is the ONLY row here whose panic was never captured.
  - **SEEN AGAIN 2026-12-31**, under the full `cargo test` on `feat/waiter-lock`, and the panic was
    STILL not captured — because I was grepping the run for `test result: FAILED` instead of keeping
    its output, so the panic text scrolled past. Three immediate reruns of the lib suite and one of
    the test alone were all green, so it remains intermittent and timing-shaped. Occurrence count is
    now at least two.
  - **HUNTED 2027-01-01, AND IT DID NOT REPRODUCE.** 55 serial runs with each run's output kept in
    its own file — 25 of `cargo test --lib` (`/tmp/flakehunt/run_N.log`) and 30 of the full
    `cargo test` (`/tmp/flakehunt2/full_N.log`) — ZERO failures. So the rate is under roughly 1 in
    55 serial runs, and both sightings were under the full suite while something ELSE was loading
    the machine (a `cargo-llvm-cov` teardown the first time). That points at contention outside the
    test rather than anything in its own logic, and it is a rate bound rather than a cause.
  - **A HYPOTHESIS IS DELIBERATELY NOT SHIPPED HERE.** `ETXTBSY` from a sibling's `fork` inheriting
    the stub's write fd fits the evidence and has none of its own, and `probe_version` returns
    `None` for BOTH a spawn failure and a timeout — so the failing assertion cannot tell them apart
    even when it does fire. A fix written against that guess would be untestable by construction.
  - **Fix** — unknown until it is seen again. Next occurrence, capture the panic; a flake that fails
    CI costs a whole run, and `release.yml` gates on CI's `verify` for the tagged commit.
    **AND THE WAY TO CAPTURE IT IS TO STOP GREPPING THE LIVE RUN.** Write the suite's output to a
    file and grep the FILE, so the panic survives the run that produced it. Twice the cost of this
    row was my own invocation, not the flake; the 2027-01-01 hunt did keep its files, which is how
    it can report a bound instead of a third anecdote.
<!-- SECTION:DESCRIPTION:END -->
