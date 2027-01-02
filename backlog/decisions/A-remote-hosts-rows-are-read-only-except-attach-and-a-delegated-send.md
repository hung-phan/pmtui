---
id: decision-106
title: A remote host's rows are read-only except attach and a delegated send
date: '2027-01-02T10:55:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `src/remote/`: `host.rs` owns every command line and the quoting, `fleet.rs`
  polls, `view.rs` turns a listing into a row. Pause, restart, remove, rename, the dial, the
  cadence, `f` and `v` all REFUSE on a remote row and name the host. The gate is
  `ProjectView::host` (`src/view/mod.rs:100`), read in the ACTION and never in the key handler,
  because every verb is reachable by key, pointer and keybar chip.
- **Evidence** — the far pmd is the sole writer of its own `state.json`, so reaching across ssh
  to write `control.json` would put two processes on a one-writer file. It is cheap because
  `session_name(id, root)` is pure and `message --list --json` already reports both, so no
  remote file is read and no remote command is added — verified against a real host where the
  computed `pm-prototypes-4ec0c3a9` answered `has-session`.
- **Rejected** — an ssh-prefixed `TmuxDriver`: its thirty-odd methods each append their own
  `Command::arg`s and ssh re-splits words on the far side, so a prefix corrupts any argument
  containing a space — and `send-keys -l -- <agent prose>` makes that remote code execution, not
  a quoting bug. Also rejected: ssh on the render path (one handshake outlasts a frame);
  dropping a host's rows when it is unreachable (that reads as sessions that ended); and a
  cadence fallback, which printed THIS machine's default as that host's heartbeat. `hosts` in
  `pmtui.json` stays hand-edited, because a `SettingKind` is one value plus one `Gesture` and an
  ssh target belongs in `~/.ssh/config` with its port, user and `ControlPersist`.
- **Consequence** — one poll thread per host; a frame reads the last answer; an unreachable host
  KEEPS its last rows. A remote row draws no cadence (`cadence_s` is always `None`). Enter
  attaches via a real `ssh -t`. `docs/SPEC.md` §2 "Scope" previously excluded "a remote control
  plane"; shipping this moves that line, and this entry is the reason it moved.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

