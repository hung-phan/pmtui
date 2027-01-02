---
id: TASK-269
title: >-
  2026-12-31 — a draining broker picks up a new build itself, so installing IS
  the trigger
status: Done
assignee: []
created_date: '2027-01-02T11:05:30Z'
labels:
  - journal
dependencies: []
ordinal: 269000
workflow_history:
  - at: '2027-01-02T11:05:30Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The human asked whether `install.sh` could install AND trigger a refresh of a running broker. The
answer turned out to be that the installer needs no new mechanism: the broker needs to WATCH, the
way pmd already does, and then replacing the binary is the trigger.

I nearly did not build it. `broker_loop.rs` carried "a broker must not self-exec and drop its
lease", and after five refuted guesses today I was not going to override a stated rule on my own
reading. I asked `pmtui-codex` which of three designs was sound instead — and it found that the
comment had no decision entry, and that the entry it leaned on rejects a holder EXITING MID-PHASE,
which is a different act from exec'ing at a boundary. Then it measured the real thing: a `--drain`
with one waiting scheduled job, binary atomically replaced at `Ready`, kept its pid, mapped the new
inode, ran the job's argv exactly once, wrote `Done`, and exited normally.

It also corrected where I would have put the call. I had said "after the refresh, where the handover
already happens"; that is LATER than necessary and leaves a whole pass of old-code work in front of
it, including staging that can turn a schema read error into a final refusal. The top of the frame
is already between synchronous operations, so the check goes there — earliest safe point, not latest.

Draining only: a broker without `--drain` is a human's own process that keeps its lease on purpose.

`install.sh` now also names a long-running holder after an upgrade, and says MANUAL HANDOVER rather
than "refreshed" — because a drain already running from an older build has no check to run and is
unreachable by anything short of stopping it. Killing it from the installer stays refused: a claim
precedes every side effect, so an exit between a claim and its launch loses that run, and an
installer cannot know it is between frames.

Codex's shell-flock alternative was rejected with reasons I would not have found: no registry
selector, so it could make successive NEW drains stand down for a waiter that never takes the role;
no reach to a pre-waiter-protocol drain; and `flock(1)` is util-linux, which macOS does not ship.

→ `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".
<!-- SECTION:FINAL_SUMMARY:END -->
