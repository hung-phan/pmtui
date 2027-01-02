---
id: decision-82
title: >-
  A worker-authored file is read like one, and a dial is clamped before it is
  pinned (2026-12-09)
date: '2027-01-02T10:55:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Remote fleet" group in `docs/decisions.md`.

- **Decision** — `observe_marker` requires a REGULAR FILE and reads at most `MARKER_MAX_BYTES`
  (64 KiB), treating anything else as no marker. `control.json`'s `human_cadence_s` is clamped to
  `[CADENCE_MIN_S, CADENCE_MAX_S]` before `retime` pins it. `session_ops::send_message` reads the
  session's real dial from its own `config.json`, and a refusal on a row NOTHING WILL START is the
  1 family rather than the 3.
- **Why** — `needs-you.json` is written by the WORKER, exactly like `checkpoint.json`, which has
  had these guards by name all along; this read had none of them.
- **AND THE FIFO BLOCKS IN THE OPEN, NOT IN THE READ** — which is why the first cut of this fix
  did not fix it. `O_RDONLY` on a named pipe waits for a writer, so a plain `File::open` wedges
  before any `is_file` test can run. MEASURED on this machine: `timeout 2 head -c1 fifo` exits
  124, and an `O_NONBLOCK` open returns at once. `state::open_unblocking` (hoisted out of
  `checkpoint.rs`, which had it, and now shared) passes `NONBLOCK | NOFOLLOW | CLOEXEC`, and the
  regular-file test is only reachable because of it. pmd then stops sweeping EVERY session it
  drives — one session's file, the whole daemon.
- **THREE READERS, not one.** The sweep's `observe_marker`, its 500 ms fast path
  `marker_revision`, and `parse_report` — which is the DASHBOARD's reader, called inside
  `render_preview` and from `view::read_agent_loop` for every Standard row. A FIFO there hangs a
  FRAME, not a daemon. The first cut guarded one of the three. Found by review.
- **The over-sized and non-regular returns RECORD the revision**, or the fast path re-opens and
  re-reads the same file every 500 ms for ever.
- **The cadence one is about who wins.** `retime` PINS what it is handed and a pinned cadence
  outranks the agent's own proposal, so a one-second value in a hand-edited `control.json` was a
  permanent nudge storm with no way back. Every other consumer clamps.
- **And `driven` was a constant false.** `pmd_drives_row(mode, None)` never says yes, because
  driving is opt-in — so `pmtui session --message` asked the pane the wrong question, told a
  caller "press Enter to open one" about a row pmd was driving, and mapped EVERY refusal to
  ask-again. On an undriven row a dead pane is settled: only a human's `Enter` opens an agent, so
  polling cannot help, which is what this surface's exit table already said. The family is decided
  from the PROBE, not from the refusal's wording, because wording is not a contract.
- **And `driven` means "pmd will ACTUALLY drive this row"** — `enabled` included, because pmd
  skips a disabled one. Without that conjunct a PAUSED Autopilot row was told "pmd starts it" and
  answered ask-again for ever. `send::refusal_is_terminal` is the ONE predicate both surfaces call:
  `message_cli` used to match refusal STRINGS and ignore `driven`, so the two reported different
  exit families for one pane, and a reworded refusal would have moved one of them silently.
- **Evidence** — eight tests. The FIFO one is the sharpest and the honest one: with the old
  `File::open` restored it HANGS rather than failing (`timeout 90` exits 124), which is what the
  product would do. The first cut's test used a DIRECTORY, which `is_file` catches without the
  OPENER ever being the question — so it passed while the hang it claimed to pin was untouched.
  The cadence test fails with `left: Some(1)`; the paused-row one falls to the wrong family when
  the `enabled` conjunct is removed; and `pane_dead` now has its own test, the half where the two
  surfaces used to disagree.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

