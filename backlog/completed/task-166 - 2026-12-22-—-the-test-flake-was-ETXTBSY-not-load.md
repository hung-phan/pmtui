---
id: TASK-166
title: 2026-12-22 — the test flake was ETXTBSY, not load
status: Done
assignee: []
created_date: '2027-01-02T11:03:45Z'
labels:
  - journal
dependencies: []
ordinal: 166000
workflow_history:
  - at: '2027-01-02T11:03:46Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — all 24 write-then-exec stub sites in the two parallel test targets now call one
`make_executable(path)`, which renames the written file aside and has a `cp` child create a new
inode under the original name. It replaces the `set_permissions(…0o755)` line and nothing else.
`state::test_support` holds it for the library; `src/bin/pmtui/tests/mod.rs` holds the binary
crate's copy, because a `#[cfg(test)]` module of the library is invisible to a separate crate.

**Why now** — the `fleet.rs` flake row had been open since 2026-12-19 as "observed, not yet
diagnosed", and it failed this change's own verification gate twice. These are UNIT tests, so CI's
`tests` job can hit them, which is the shape that blocked the v0.3.11 release gate.

**What was measured** — `cargo test --lib` failed 3 of 4 consecutive runs with `ssh: Text file busy
(os error 26)`, in a different `fleet` test each time. Converting `fleet.rs` alone made that green
and the next gate failed identically in the BINARY crate, in `remote_gates`, on a quiet machine —
which is what turned "ten files are a latent shape" into "convert both targets". Green 3 runs out of
3 across the whole suite afterwards, 3132 tests each. → `docs/decisions.md`, "a stub nobody can exec
yet is not a failure" (2026-12-22).

**Follow-ups** — `tests/integration/` has 29 more such sites and was not converted; it runs
`--test-threads=1` and has never been seen failing this way. One row in `docs/review-backlog.md`.
<!-- SECTION:FINAL_SUMMARY:END -->
