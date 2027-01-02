---
id: TASK-11
title: '2026-12-04 — `pmtui session`: remote lifecycle actions actually work'
status: Done
assignee: []
created_date: '2027-01-02T11:01:09Z'
labels:
  - journal
dependencies: []
ordinal: 11000
workflow_history:
  - at: '2027-01-02T11:01:10Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a third CLI surface (`src/bin/pmtui/session_cli.rs`) with `--pause --resume
--rename --tier --cadence`, a shared core (`src/bin/pmtui/session_ops.rs`) called by both the
dashboard key and the CLI, and `remote::host::session_argv` so the dashboard delegates over ssh.
`p`, `m`, `R` and the cadence now work on a remote row; `Registry::update` gained a typed
`UpdateError` so an exit code derives from a variant rather than from prose.

**Why** — those actions write `registry.json`/`config.json`/`control.json` on the host that owns
the session, and one pmtui owns a registry. Reaching across ssh to write them would put two
dashboards on one file, so the owning host's own pmtui performs the write under its own lease.
Refusing was a placeholder, not the design.

**Evidence** — verbs exercised against a scratch registry: pause/resume/rename/tier/cadence all
exit 0, the idempotent repeat reports `was already …` and still exits 0, an unknown id exits 1,
two verbs or a bad `--tier` exit 2. Version skew proven LIVE against the real dev-dsk (which runs
0.2.6 and predates the surface): pressing `p` on a remote row shows "devbox needs a pmtui update
(Settings → Host updates)". `cargo test --lib` 1221/2 and `--bin pmtui` 1155/4, both at the
pre-existing macOS baselines; clippy 22 = baseline.

Three defects found and fixed while building: `--tier` failed on a session with no `config.json`
(a fresh row — now created, while a corrupt one still refuses rather than resetting the dial);
a `--json` usage error was wrapped in `pmtui: … see --help` and so unparseable, which defeated
the whole point of the skew document; and an `invalidate()` added to force a re-poll made every
row from that host VANISH for five seconds, which breaks the keep-last-known rule — reverted.

**Follow-ups** — `restart`, `remove`, `fork` and the decision view need a `Driver`/`Pmd` or the
spawn broker and are staged, not half-moved. The remote preview is still unwired. The happy path
is UNVERIFIED end to end: the release binary is macOS arm64 and the dev-dsk is Linux x86_64, so
no matching build is installed there yet.
<!-- SECTION:FINAL_SUMMARY:END -->
