---
id: decision-245
title: 2026-12-23 — a backlog row outlived its own fix by twelve days
date: '2027-01-02T10:58:39Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`remote::tests::fleet` carried a row titled "a unit test that only fails inside the full parallel
run", with four observations across three test names and no captured panic. A measurement closed it
without a line of code.

**The dates settle it.** The row and all four observations landed in `0156b4b` (2026-12-09) and the
text was never edited after. `state::test_support::make_executable` landed in `3241165` (#206,
2026-12-21) — TWELVE DAYS LATER — and all three named tests call it today
(`fleet.rs:314`, `:1435`, `:1658`). `docs/decisions.md`, "a stub nobody can exec yet is not a
failure", records the same failure re-run and diagnosed: ETXTBSY from a sibling `fork` holding a
write descriptor across the exec window. The row's own guess was right and someone else fixed it.

**110 post-fix runs, 0 failures**, across default threads and `--test-threads=1`, quiet and under a
32-core fork-churn load, plus 30 full `--lib` runs under load. The counts alone do not close it — a
clean sample is evidence only for the window sampled — but combined with the timeline they do.

**Why four observations produced zero causes, which is the finding worth keeping.** All three tests
sit on paths that DISCARD the spawn error: `remote/fleet.rs` takes `let Ok(mut child) = … else` and
`serve_channel` maps an `ETXTBSY` spawn into a bare `true`. That is CORRECT — a local spawn failure
says nothing about the far side — but it means the panic can only ever read
`left: true, right: false` or "the channel never recorded its child". `Text file busy` never appears.
If this shape is ever seen again, `strace -f -e trace=execve` is the only way to see the errno;
`RUST_BACKTRACE` will not show it.

**Fork exhaustion was tested and ruled out**, by squeezing `RLIMIT_NPROC` until `fork` failed: it
panics LOUDLY at `test_support.rs:33` with a named cause, because `make_executable`'s `cp` is the
first fork in the test. It could never present as the quiet assertion failure the row described.

**Consequence.** Before measuring a flake row, check whether its suspected mechanism already has a
decision entry. This one cost a measurement that a `git log -S` would have answered.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

