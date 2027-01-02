---
id: TASK-205
title: 2026-12-24 — the integration fixture sweeps the servers a killed run abandoned
status: Done
assignee: []
created_date: '2027-01-02T11:04:24Z'
labels:
  - journal
dependencies: []
ordinal: 205000
workflow_history:
  - at: '2027-01-02T11:04:25Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `tests/integration/pmtui_fixture.rs` gains `reap_abandoned_servers`, called once
per test process before it names its own sockets: it kills any `am-*-<pid>` tmux server whose
owning pid is dead, and deletes the socket file. New `tests/integration/fixture_reaper.rs` covers
both directions. No production source file is touched.

**Why** — teardown is `Drop`, and `Drop` does not run on SIGKILL, so a cancelled run leaves its
servers alive holding whatever their panes started. Found while checking for leaks after an
unrelated gallery run: five live scratch servers from four DEAD runs, one holding a `claude` REPL
started Dec 23 09:33 — alive 21 hours. The same class had already cost a 7h22m orphaned REPL
earlier in the same day, which makes it recurring rather than an incident.
→ `docs/decisions.md`, "a killed test run cannot clean up after itself".

**Evidence** —

- The leak, before the fix: `am-rsta-3744493`, `am-rsth-3744493`, `am-spwnesta-3603649`,
  `am-spwnesth-3603649`, `pm-l2-degrade-1571221` all answered `list-sessions`; runs 3744493,
  3603649, 1571221 and 2940286 were all `DEAD`; `pgrep -af claude | grep -c tmpwcYCTL` was `3`.
  Cleaned up by hand; only the real `pmd` socket was left live afterwards.
- `cargo test --test integration fixture_reaper -- --ignored --test-threads=1` — 2 passed.
- MUTATION CHECK: replacing the sweep's `Command::new("sh")…status()` with `let _ = script;` fails
  `the_sweep_kills_a_server_whose_owning_run_is_dead` with
  `am-reapchk-566288 names a dead owner and the sweep left it running`, and leaves
  `the_sweep_spares_a_server_whose_owning_run_is_alive` passing — so the kill half is really
  asserted and the spare half is not asserting a vacuous truth. Restored and re-ran green.
- NOT run yet at the time of writing this entry: the full required suite and the whole ignored
  integration leg. This change is test-only, but it runs inside the fixture every acceptance test
  builds, so the full leg is what proves it harmless.

**The fix was observed working on a live run.** While the ignored leg was running, the socket
directory showed its own two servers (`am-spwcancela/h-624463`, pid alive) KEPT and every dead
run's socket already gone — the spare half and the kill half, both in situ rather than in a test.

**Follow-ups** — none in code. The sweep covers `am-*`, which is every socket the repository
creates; it deletes an inert `am-*-<pid>` file too, because a dead owner whose server already
exited still fails `kill -0`. The 20 remaining pid-less sockets (`pmdog`, `pm-race`, `probe-a`,
`pmbindchk`, `esc-proof-*`) matched nothing under `tests/`, `src/` or `scripts/`: they were ad-hoc
servers started BY HAND during live-tmux testing, not by any code here. Deleted by hand, and
deliberately NOT added to the sweep — a fixture that deletes sockets the repository never created
would be reaching outside its own namespace.
<!-- SECTION:FINAL_SUMMARY:END -->
