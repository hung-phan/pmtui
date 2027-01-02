---
id: decision-249
title: >-
  2026-12-23 — the integration target shares the exec guard rather than copying
  it
date: '2027-01-02T10:58:44Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
The 29-site ETXTBSY row is closed: 23 sites across 17 files under `tests/integration/` wrote an
executable stub with `fs::write` plus a `chmod` child and then ran it — the exact `fork`/`exec` race
that `docs/decisions.md`, "a stub nobody can exec yet is not a failure", measured in the library and
binary targets.

**Chosen: ONE helper, reached by path.** `tests/integration/main.rs` gains
`#[path = "../../src/state/test_support.rs"] mod test_support;`. The helper is `#[cfg(test)]` inside
the lib crate so this target cannot `use` it, and the row explicitly sanctioned a third copy — but a
third copy of a race guard is a third thing to keep true. The binary crate's copy stays, because it
predates this and removing it is its own change. No `Command::new("chmod")` or `set_permissions` on a
fresh script remains anywhere under `tests/integration/`.

**The row's count was 29; the real count is 20 call sites across 15 files.** 22 FILES are made
executable, because two of the sites are `for f in [&claude, &tmuxw]` loops. And 29 has a
provenance: it is the number of `make_executable` MENTIONS in `src/` — this file's own earlier entry
miscopied into the row. (My first pass said 23, which counted diff lines rather than call sites.)

**Two sites were not the shape the row described, and were converted anyway.** `stubs.rs:95` and
`:168` ran a `chmod +x` CHILD rather than `set_permissions`, and `pmd_refresh.rs:20` is an
`fs::copy` of the real `pmd` binary rather than an `fs::write` of a script. All three carry the
identical race — the destination is opened for write, then exec'd. Two `PermissionsExt` uses in
`decider_bench.rs` and `nudge_judge.rs` only READ `mode() & 0o111` and were left alone.

**Rejected: un-gating `pub mod test_support`** so the target could `use agent_manager::…`. That
compiles a test-only helper and its `cp` child into the SHIPPED library.

**One consequence to know.** `make_executable` leaves a non-executable `<stem>.written` sibling, so
acceptance fixtures' temp dirs now contain them. `doctor`'s `snapshot_tree` sees them in BOTH
snapshots and `pmd_refresh`'s two calls collide on `pmd.written` harmlessly (same binary), so the
77-test suite passes — but a future test that asserts on a DIRECTORY LISTING will see them.

**Not verified by `cargo test`.** This whole target is `#[ignore]`d, so the unit suite cannot
exercise one line of it; only the real-tmux run can. The conversion is mechanical and changes no
assertion, which is why it is safe to take on that basis.

**A SECOND stale row retired with it**, found by the same pass: "`remote::tests::fleet` goes red
under load because its fake `ssh` hits ETXTBSY" (2026-12-19). `fleet.rs` calls the helper at eight
sites today. That row's own analysis was RIGHT and incomplete — it refuted write-then-`rename` on
the grounds that "`rename` does not change the inode, and the inherited fd refers to the inode" —
and the landed helper goes further than the route it refuted: it renames the file aside AND has a
`cp` CHILD create a brand-new inode under the original name, so the inode being exec'd was never
open for writing in a process `cargo test` can fork. Two rows have now outlived this one fix.

**Operational note for parallel worktrees.** Two acceptance runs on this box wrote
`/tmp/integration.log` at once and interleaved; one run's log held another's `FAILED` line and a
third's tmux socket names. Only the exit code was trustworthy. A per-run log path is not optional
when worktrees run the acceptance binary concurrently.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

