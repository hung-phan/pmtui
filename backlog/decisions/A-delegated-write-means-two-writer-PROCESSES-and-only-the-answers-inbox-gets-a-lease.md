---
id: decision-31
title: >-
  A delegated write means two writer PROCESSES, and only the answers inbox gets
  a lease
date: '2027-01-02T10:54:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `answers.json` is written under `lease::write_lock_path` across its whole
  read-modify-write (`state::try_append_answer`), and a contended inbox is the RETRYABLE family.
  `config.json` and `control.json` are deliberately LEFT unleased. `lease::registry_write_lock_path`
  is renamed `write_lock_path`: the lock was always keyed by the protected file's path alone, and
  the registry is no longer the only file that needs one.
- **Evidence** — "one pmtui owns a registry" is about DASHBOARDS, not processes. A dashboard
  delegating a verb runs a second pmtui process on the owning host (`pmtui session --answer`), so
  that host now has two writers of the same file. `append_answer`'s own doc comment asserted the
  opposite — "pmtui is the sole writer of `answers.json` ... so rewriting the pruned set here is
  race-free" — which stopped being true the moment `--answer` shipped. The loser of the race drops
  a human's typed prose with nothing on screen to say so, and the pruning rewrite means the whole
  file, not one entry, is at stake.
- **Rejected** — leasing `config.json` too. Three of its five read-modify-writes span a human
  prompt (`m` into Autopilot asks for the goal and writes on submit, `src/bin/pmtui/app/
  autopilot.rs`), so the lease would be held across a keystroke-paced wait — a lease that can be
  held for a minute is worse than the update it protects. `control.json`'s two writes are tight,
  but both losses are VISIBLE and recoverable: a dropped `human_cadence_s` leaves the old cadence
  drawn on the row, and a dropped `wake_generation` bump means the session waits for its normal
  cadence, so the human presses the key again. A lost answer is neither.
- **Consequence** — a new writer of `answers.json` goes through `append_answer`/`try_append_answer`,
  never through `read_json_or` + `write_json_atomic`. Any future delegated verb that writes
  `config.json` or `control.json` re-opens the rejection above, and the measurement it needs is
  whether that write can be made prompt-free.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

