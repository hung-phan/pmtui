---
id: TASK-13
title: >-
  2026-12-05 — The coverage gate found two dead remote branches; `s` and `c` now
  work on a remote row
status: Done
assignee: []
created_date: '2027-01-02T11:01:11Z'
labels:
  - journal
dependencies: []
ordinal: 13000
workflow_history:
  - at: '2027-01-02T11:01:12Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- `App::begin_send` and `App::begin_cadence_edit` build their state for a remote row WITHOUT the
  local registry. Both previously bailed with `"<id> is gone from the list"`, which made the
  delegating submit branches below them UNREACHABLE — `s` and `c` did nothing on a remote row.
- `SessionSummary` gained `cadence_s` (one field, through the one constructor), so the cadence
  field opens on the heartbeat that host is really using rather than on THIS machine's default.
  A remote row now draws a cadence on its state line.
- `session_cli::SessionDeps` gained `driver: &dyn Fn(&str) -> Box<dyn Driver>`; `--remove` and
  `--message` take it instead of constructing a `TmuxDriver` inline.
- `RemoteFleet::seed_preview_for_test`, so a render test can reach the frame AFTER the background
  capture lands.
- New tests: `src/bin/pmtui/tests/remote_gates.rs` (one per gate site, plus the remote preview and
  the list merge), remote drains in `tests/session.rs`, the parent's cancel receipt in
  `tests/session_ops.rs`, the two pane verbs in `tests/session_cli.rs`, `submit_add_host` and
  `deliver_remote` in `tests/remote_ops.rs`, two pause error branches in `tests/lifecycle.rs`, and
  a `RemoteHost` round-trip in `src/remote/tests/host.rs`.
- Docs: `docs/SPEC.md` moves "a remote control plane" into scope and gains "Sessions on Another
  Host"; `AGENTS.md`'s "a remote row MANAGES NOTHING" invariant replaced with what is actually
  delegated; two entries appended to `docs/decisions.md`.

**Why** — CI run `47504933208` failed the 95% per-file gate on 14 files. Reading the uncovered
regions rather than only raising the number is what surfaced the two dead branches: the submit
halves had tests, the openers did not, and nothing joined them.

**Evidence** — `real-tmux` green in the same run (12m19s), which was the proof missing all along
for the `remove` extraction, the registry lease and the remote module. Local suites: lib 1236/0,
bin 1246/0, clippy 0. A LOCAL coverage run taken while source was being edited produced numbers
far worse than CI's (session_cli 55.9% vs CI's 80.3%, plus files CI passes) — llvm-cov demangles
against the binary on disk, so editing during a run invalidates the report. Do not edit during a
coverage run.

**Follow-ups** — `main.rs`, `app/mod.rs`, `keys.rs` and `spawn_harvest.rs` still need their new
arms covered; `^u` still does not clear a one-line `Field`.

---
<!-- SECTION:FINAL_SUMMARY:END -->
