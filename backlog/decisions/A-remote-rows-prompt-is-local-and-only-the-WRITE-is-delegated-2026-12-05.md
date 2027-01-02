---
id: decision-105
title: A remote row's prompt is local and only the WRITE is delegated (2026-12-05)
date: '2027-01-02T10:55:55Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

Supersedes the "read-only except attach" entry above for `s` and `c`.

- **Decision** — `App::begin_send` and `App::begin_cadence_edit` open their field for a remote
  row WITHOUT reading the local registry: the send target is built from the view plus the root
  the listing carries, and the cadence field opens on `SessionSummary::cadence_s`. The submit
  halves were already delegated (`deliver_remote`, `delegate_if_remote(&["--cadence", …])`).
- **Evidence** — both openers resolve the row through `Registry::load(&self.registry_path)` and
  bail with `"<id> is gone from the list"` when it is absent, which a remote row always is. So
  the delegating submit branches were UNREACHABLE: `s` and `c` on a remote row answered "gone
  from the list" while the code that would have handled them sat below. Caught by writing one
  test per gate site (`src/bin/pmtui/tests/remote_gates.rs`), which is why the file drives every
  site rather than a sample.
- **Rejected** — gating the keys instead: every verb is reachable by key, pointer and keybar
  chip, so a key-level gate leaves two ways in. Also rejected: falling back to this machine's
  `DEFAULT_CADENCE_S` for the field's opening value — that printed OUR default as that host's
  heartbeat, the same defect the entry above rejected for the row's state line.
- **Consequence** — `SessionSummary` gained `cadence_s`, so a remote row DOES draw a cadence now
  (the line above's "always `None`" no longer holds). `UiMode::EditingCadence::root` is unused on
  the remote path; the submit delegates before reading it.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

