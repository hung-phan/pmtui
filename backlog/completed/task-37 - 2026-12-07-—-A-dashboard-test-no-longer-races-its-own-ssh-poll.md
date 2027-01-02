---
id: TASK-37
title: 2026-12-07 — A dashboard test no longer races its own ssh poll
status: Done
assignee: []
created_date: '2027-01-02T11:01:35Z'
labels:
  - journal
dependencies: []
ordinal: 37000
workflow_history:
  - at: '2027-01-02T11:01:36Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `RemoteFleet::idle_for_test` (`src/remote/fleet.rs`) builds the fleet with no
poll thread; the 18 fixtures in `remote_gates.rs`, `remote_ops.rs` and `settings.rs` use it. Only
`App::new` still calls `spawn`. `a_polled_pane_set_answers_before_any_seeded_preview` pins the
precedence that made the old form fragile.

**Why** — `remote_gates::a_remote_row_says_loading_until_its_capture_answers` failed one CI run on
PR #62 and passed the next two with no change between them. `pane_gone` reads the poll's pane set
BEFORE the seeded preview, and the fixture never seeded a pane set, so the assertion held only while
the thread had not answered. Secondary: a spawned fleet runs real ssh from a unit test.

**Evidence** — `cargo test --all-targets -- --test-threads=1` (CI's own form) green; the new
precedence test was checked by reverting the `seed_panes_for_test` line. The coverage gate was run
LOCALLY for the first time (Homebrew LLVM + `cargo-llvm-cov`): dropping the 18 threads took
`remote/fleet.rs` from 95.9% to 94.0% regions, under the gate, because they had been covering the
poll's success arm by accident — `a_spawned_poll_fills_its_hosts_snapshot` covers it deliberately
and the file is back at 95.6%/96.2%. Both numbers measured against a stash of clean `main`. The ssh exposure was
measured rather than assumed: `ssh -G devbox` on this machine resolves to hostname `devbox` with no
config alias, so it fails to resolve — latent, not active.

**Follow-ups** — the `g`/`i`/`e`/`w` wrong-machine-write risk is still open; see the entry below.
<!-- SECTION:FINAL_SUMMARY:END -->
