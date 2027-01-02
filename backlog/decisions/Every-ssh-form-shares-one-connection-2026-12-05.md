---
id: decision-98
title: Every ssh form shares one connection (2026-12-05)
date: '2027-01-02T10:55:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `host::multiplex` adds `ControlMaster=auto`, `ControlPath=<dir>/%C` and
  `ControlPersist=300` to every ssh invocation, including the attach. `RemoteFleet` creates the
  directory. `POLL_INTERVAL` 5s → 2s and `PREVIEW_TTL` 4s → 700ms followed.
- **Evidence** — measured against a real dev desktop: `ssh … true` took **1.86s** cold and
  **0.10s** over a held-open master, three runs each. Every poll, every preview fetch and every
  delegated keypress paid the cold number, which is what a human reported as lag — and it also
  forced the TTLs up, so a remote transcript was 4s stale where a local one is 400ms.
- **Rejected** — forwarding the far tmux socket with `ssh -L` and running a local `tmux -S`
  client: tmux's protocol passes FILE DESCRIPTORS over that socket (`SCM_RIGHTS`, the client hands
  the server its tty), and ssh forwards a byte stream and drops ancillary data, so the client
  cannot hand over a terminal. It would also couple the two tmux versions. Also rejected FOR NOW:
  one long-lived `pmtui` on the far side over a single ssh pipe — the right end state, and it
  could push instead of being polled, but it is a wire protocol with versioning, lifecycle and
  reconnection to own, and multiplexing already buys 18x.
- **Consequence** — the first call per host still pays a handshake. `%C` is ssh's own hash, so one
  socket per (user, host, port) and no socket named after text a human typed. A UNIX socket
  address is ~104 bytes, and ssh FAILS the connection on a longer path, so `control_path` refuses
  over 90 and `multiplex` then returns nothing at all: slower beats broken.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

