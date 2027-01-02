---
id: TASK-181
title: 2026-12-22 — deleting dead code found a property nothing was pinning
status: Done
assignee: []
created_date: '2027-01-02T11:04:00Z'
labels:
  - journal
dependencies: []
ordinal: 181000
workflow_history:
  - at: '2027-01-02T11:04:01Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Driver::liveness`, its default, the `Liveness` enum and `TmuxDriver`'s
implementation are gone (`src/tmux/driver.rs`, `src/tmux/real.rs`, `src/tmux/mod.rs`), with their
fake impls and tests. Two assertions moved rather than died: into
`observe_server_names_the_process_behind_the_socket` (`tests/integration/driver.rs`) and
`every_optional_probe_defaults_fail_safe` (`src/tmux/tests/driver.rs`). The backlog row is ticked and
deleted. Reasoning in `docs/decisions.md`, "a superseded probe is removed, and its measurements are
not".

**Why** — zero production callers, and the hazard is live rather than hypothetical: the terminate
audit two changes ago named `liveness` as the cautionary tale WHILE reaching for a probe of exactly
its shape. A documented, superseded, identity-blind API is the next reader's obvious choice.

**Evidence** — the row's own precondition was verified before acting, which is the discipline this
window kept earning. `observe_server`'s real-tmux test covers every case the deleted tests prove, in
a strictly stronger form including the live-but-EMPTY server that disproved the first `liveness`.

Then the cleanup turned up something the row did not mention.
`the_default_liveness_never_claims_an_absence_it_cannot_prove` pinned that a trait DEFAULT must never
promote a two-valued `false` into proof — and NOTHING pinned the same property for `observe_server`.
Checked, not assumed: `every_optional_probe_defaults_fail_safe` covers eleven other defaults and not
that one. So deleting the test would have removed the only coverage of the invariant, on the API that
replaced the one being deleted. A cleanup would have quietly cost coverage. It is now asserted
against `MinimalDriver`, in the test that exists for exactly this.

Gates: `cargo fmt --all` (two double-blank-lines the deletions left, fixed), `cargo clippy
--all-targets -D warnings` clean, `cargo test` 1726 bin + 1387 lib, 0 failed, failure NAMES captured,
and the ignored real-tmux suite.

**Follow-ups** — none. The row is closed rather than deferred.
<!-- SECTION:FINAL_SUMMARY:END -->
