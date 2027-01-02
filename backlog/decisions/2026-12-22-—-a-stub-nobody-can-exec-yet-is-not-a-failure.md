---
id: decision-214
title: 2026-12-22 — a stub nobody can exec yet is not a failure
date: '2027-01-02T10:58:01Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** A test that writes an executable and then runs it does not exec the inode it wrote.
`make_executable` renames the written file aside and has a `cp` CHILD create a brand new inode under
the original name, so the inode the test execs was never open for writing in a process `cargo test`
can fork. It is the one way the parallel test targets create a stub: `state::test_support` for the
library, and a copy in `src/bin/pmtui/tests/mod.rs` for the binary crate, which cannot see a
`#[cfg(test)]` module of the library.

**Evidence.** `cargo test --lib` failed in 3 of 4 consecutive runs with
`ssh: Text file busy (os error 26)`, and in a DIFFERENT test each time — six `remote::tests::fleet`
tests across four runs. Converting `fleet.rs` alone made that green, and the next full gate failed
the same way in the BINARY crate:
`alpha: could not reach devbox (Text file busy (os error 26))`, from
`remote_gates::restarting_confirms_locally_and_is_performed_by_the_host`, on a quiet machine. Every
one of these tests already used its own temporary directory and its own file name. The error is
`ETXTBSY`: Linux refuses to exec an inode while any live process holds a write descriptor to it.
`std::fs::write` closes immediately, but `cargo test` forks children on other threads throughout a
run, and a child forked in that instant inherits the descriptor and keeps it until it execs. All 24
write-then-exec sites in the two parallel targets were converted, and the whole suite was then green
3 runs out of 3.

**Alternative rejected.** Unique names and separate temporary directories, which these tests ALREADY
had: the race is per-INODE, so a distinct path does not avoid it. Writing atomically with
`state::write_atomic` does not help either — a rename keeps the inode. Retrying the exec on
`ETXTBSY` was rejected because the exec happens in PRODUCTION code (`remote::fleet::fetch` spawning
`ssh_bin`), so the retry would have to be a pre-exec in the helper, which runs each stub body an
extra time — and some of these bodies do more than print.

**Consequence.** A new stub written with a bare `std::fs::write` plus `set_permissions(…0o755)`
re-arms the flake; `make_executable` replaces that line and nothing else, so there is no reason to
write the old form. `tests/integration/` still has 29 such sites and was NOT converted: that target
runs `--test-threads=1`, it has never been observed failing this way, and a change there would rest
on a measurement it did not produce. It is one row in `docs/review-backlog.md`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

