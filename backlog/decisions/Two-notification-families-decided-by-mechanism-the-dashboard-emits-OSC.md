---
id: decision-50
title: Two notification families, decided by mechanism; the dashboard emits OSC
date: '2027-01-02T10:54:55Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Escalation" group in `docs/decisions.md`.

- **Decision** — `src/escalation/`: a notification either RUNS A PROGRAM (`ProgramNotifier`, one
  `Wire` arm per argv) or WRITES BYTES TO A TERMINAL (`OscNotifier`). The program family shares
  one body of delivery code; each delivery is a detached thread whose failure LATCHES that
  transport off. OSC 777 (`src/escalation/transport.rs:417`) is emitted by pmtui
  (`src/bin/pmtui/app/needy_notify.rs`, end of `refresh`).
- **Evidence** — every notifier program can block, each for its own reason: `notify-send` on a
  synchronous D-Bus call, `cmux` on a per-attach TCP relay that keeps accepting connections
  while refusing to answer its auth challenge. The daemon loop is single-threaded. OSC 777 is
  MEASURED against cmux: OSC 9 and OSC 99 emitted the same way produced nothing. It is
  terminated by ST (`ESC \`) rather than BEL because the sequence that actually raised a
  notification was typed by hand into a cmux tab and ended in ST — both terminators are valid
  and most terminals take either, so this is a measured default over an untested one. The same
  bytes written into another process's pts were silently dropped, and a tmux server between the
  writer and the surface swallows the sequence (measured with `allow-passthrough on`, from an
  agent pane).
- **Rejected** — a PATH probe before registering a program transport: a program the machine does
  not have is a spawn error, which is not transient, so the latch already warns once and then
  costs nothing. pmd as the OSC emitter: a pmd this pmtui started has its stderr in `pmd.log`,
  and an inherited terminal fd would corrupt the live frame. `DEFAULT_TRANSPORTS`
  (`src/escalation/transport.rs:200`) as all of them: the integration suite launches the real
  `pmd` binary, so on by default every test that drove a session to an escalation fired a real
  notification into the developer's own terminal and spawned a `cmux` that can hang 15 s.
  Opt-in costs one flag; a flag on every pmd launch site costs more and missing one is silent.
  Also rejected: `advise::sanitize_control_bytes` for the escaping — its doc restricts it to
  harness-quoted worker text for a different reason.
- **Consequence** — transports are asked for by name (`pmd --notify log,cmux,osc`), and an
  unknown name is a usage error naming itself, because a transport that was asked for and
  silently skipped makes every missing notification look like that transport failing. The OSC
  notifier writes its own stderr and only when that is a terminal. Notification is
  edge-triggered and seeded silently in `App::new` (`refresh` runs several times a second), and
  excludes `Stuck` — it can flap, and one notification per flap teaches the human to ignore all
  of them — and paused rows, which are not loud on screen either. Agent-authored text is escaped
  locally where it enters the sequence: `0x07` would terminate it early, `0x1b` would start
  another, and `;` would shift the body out of its slot.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

