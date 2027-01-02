---
id: TASK-195
title: 2026-12-23 — the kill carries the identity instead of reconnecting by path
status: Done
assignee: []
created_date: '2027-01-02T11:04:14Z'
labels:
  - journal
dependencies: []
ordinal: 195000
workflow_history:
  - at: '2027-01-02T11:04:15Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `Driver::terminate_bound` and `Driver::request_stop_bound` (`src/tmux/driver.rs`),
implemented in `src/tmux/real.rs` as ONE `if-shell -F` connection that tests `pid` and `start_time`
and holds the mutation in its true branch, classified by the markers both branches print
(`classify_bound_kill`, `only_on_server`, `plain_name`). `session_ops::remove` carries the attested
identity out of `reach_for_removal` as `Reach::EndIt { bound }`; the harvest's cancel passes
`recorded`. `request_stop`'s signal tail is now the shared `term_group`. Everything with nothing
recorded passes `None` and keeps the unbound call.

**Why** — `observe_server` cleared a server and `terminate` then opened its OWN connection to the same
ADDRESS. A socket path is an address, so the process behind it can change in between, and
`kill-session`'s stderr carries no `#{pid}` to notice. `Killed` ruled out silence and never
substitution.

**Evidence** — the three outcomes reproduced on this devbox (tmux 3.6a) before any code was written,
on a private socket, with a keeper session: wrong `start_time` → rc 0, `pmmismatch`, target ALIVE;
correct pair, absent target → rc 1, `pmbound`, `can't find session: nosuch`; correct pair, present
target → rc 0, `pmbound`+`pmkilled`, session gone, and the next invocation reports no server. Two more
measured here: a socket nothing listens on prints no marker (`error connecting to`), and a
live-but-empty server (`exit-empty off`) with a MATCHING identity prints `pmbound` and `no current
target` — the case that settled reading markers rather than stderr. Five new tests
(`src/tmux/tests/bound_kill.rs`, `tests/integration/driver.rs`,
`src/bin/pmtui/tests/session_ops.rs`, `src/bin/pmtui/tests/spawn_jobs.rs`) and four mutations, each
failing the named test — listed in `docs/decisions.md`, "a kill reaches the server the probe cleared".
`cargo test`, `clippy -D warnings`, `fmt --check`, `cargo audit` and the real-tmux acceptance suite
all run. Local coverage was NOT read as a verdict (no `rustup` here).

**Follow-ups** — `fork_core::discard`, the `job_engine` reaps and `daemon::reap` still kill unbound,
each for a reason recorded in the decision; binding `job_engine` needs `StepHandle.server` threaded
through `JobRun`, which is its own change.

---
<!-- SECTION:FINAL_SUMMARY:END -->
