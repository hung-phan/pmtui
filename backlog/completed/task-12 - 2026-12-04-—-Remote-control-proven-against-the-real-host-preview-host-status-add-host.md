---
id: TASK-12
title: >-
  2026-12-04 — Remote control proven against the real host; preview, host
  status, add-host
status: Done
assignee: []
created_date: '2027-01-02T11:01:10Z'
labels:
  - journal
dependencies: []
ordinal: 12000
workflow_history:
  - at: '2027-01-02T11:01:11Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- Built this branch ON devbox (cargo 1.98.1) and installed it over the `install.sh` layout
  (`~/.local/libexec/agent-manager/{pmd,pmtui}`, replaced by `mv` so pmd's inode-watch
  self-refresh fires), keeping a backup at `agent-manager-backup-v0.2.6`.
- Remote PREVIEW: `RemoteFleet::preview` caches a `capture-pane` per remote pane, fetched on a
  background thread with an in-flight guard (`PREVIEW_TTL` 4s, 200 lines).
- Remote host TROUBLE is now rendered in the status bar. `HostSnapshot::trouble` had been
  computed since the feature's first commit and displayed nowhere.
- Add-host: `Settings → Remote hosts` opens a one-line field; `RemoteFleet::add` starts one more
  poll thread so a new host works WITHOUT a restart.
- `cargo-audit` and `cargo-llvm-cov` installed (they were the two gates unrunnable all session).

**Why** — the remote write path was unverified end to end: the release binary is macOS arm64 and
the dev-dsk is Linux x86_64, so no matching build existed there. Building on the host removed the
blocker. The preview and the host-status line were the two things that made remote rows feel
second-class; add-host removes the hand-edit.

**Evidence** — delegated rename landed on the REAL registry
(`montage` → `montage-remote-test`, confirmed by reading the far file), the full UI path worked
(`/` switcher selected the remote row, `R` renamed it, the far registry changed), and the tier
round-tripped on the host (`on autopilot` → `was already on autopilot` → `on standard`). All 10
sessions survived the binary swap and pmd re-execed in place (same PID). montage restored to
`display_name: None`, `autonomy: standard`. The remote preview renders devbox's live claude
transcript on the Mac. An unreachable host now shows `· ghostbox Could not resolve hostname…`.
`cargo audit`: no vulnerabilities, 2 allowed warnings (unsound `xattr`, yanked
`pin-project-lite`). Suites at baseline throughout: lib 1221/2, bin 1156/4, clippy 22.

Two defects found by testing on the real host: a value flag swallowed the next flag
(`--rename --json` stored the literal name `"--json"` on a live registry — now a `--`-prefixed
value is a usage error, while an empty name stays expressible), and reusing the rename overlay
verbatim made the host prompt read "Rename · a remote host / current: ssh target…", so the
one-line overlay was extracted with its own words. Also noted: `^u` does not clear a one-line
`Field` — it inserted a literal `u`. Pre-existing, not fixed.

**Follow-ups** — `restart`, `remove`, `fork` and the decision view for remote rows. These need a
`Driver`/`Pmd` or the spawn broker and are deliberately NOT half-landed, since `remove` purges
state and writes a cancel receipt. The integration suite has not run since the orphan fix.
<!-- SECTION:FINAL_SUMMARY:END -->
