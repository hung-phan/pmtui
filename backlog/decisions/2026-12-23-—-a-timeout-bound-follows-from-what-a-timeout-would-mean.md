---
id: decision-260
title: 2026-12-23 — a timeout bound follows from what a timeout would mean
date: '2027-01-02T10:58:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `the_version_probe_reads_stdout_and_gives_up_on_failure_or_a_hang` names its two bounds
`no_timeout` and `timeout_is_the_answer`, and the generous one is 120s.

**Evidence.** The row blamed an uncaptured flake and said the fix was unknown until it recurred, but
its own comment claimed "only the hang case uses the short bound" and that was wrong TWICE: two of
the four assertions used it, and the absent-binary case never consumes a bound at all, because
`probe_version`'s `spawn().ok()?` fails immediately with no child to wait for (`launch.rs:577`).

**The principle the comment was missing.** `probe_version` answers `None` when the child outlives the
bound, so a timeout is INDISTINGUISHABLE from a real result:

- `ok` expects `Some`, so a slow exec under load is a FALSE FAILURE. It is the only assertion here
  that can fail wrongly, which matches the reported conditions — a `cargo-llvm-cov` teardown running
  on the same machine.
- `fails` expects `None` for a non-zero exit, and a timeout answers `None` too, so it cannot fail
  wrongly but CAN pass for the wrong reason.
- `hangs` expects `None` BECAUSE of the bound, so a short one cannot change its verdict.
- `absent` never waits at all.

So the bound belongs to the first two groups for correctness and to the third for speed, and 120s
costs nothing: a healthy `echo` exits in milliseconds, and the bound only binds when something is
pathologically slow.

**NOT CLAIMED: that this fixes the flake.** The panic was never captured, so which assertion failed
is still unknown, and the row stays open for that. This makes the bound choice reviewable instead of
arbitrary, and corrects a note that sent the row's own author at the wrong assertion.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

