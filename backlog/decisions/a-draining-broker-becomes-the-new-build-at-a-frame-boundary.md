---
id: decision-330
title: a draining broker becomes the new build at a frame boundary
date: '2027-01-02T11:00:30Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31, ANSWERING the comment in `broker_loop.rs` that said "a broker must not self-exec and
drop its lease", and alternative (3) of "a process that predates its file should say so", which
rejected making a holder exit when it notices.

**The comment was reasoning, not evidence**, and I nearly honoured it as a measured rule. It had no
decision entry; the entry it leaned on rejects a holder EXITING MID-PHASE, which is a different act
from exec'ing at a boundary. `pmtui-codex` found that distinction after I asked rather than
assuming, and then measured the thing itself.

**Measured.** A real `--drain` with one waiting scheduled job, its binary atomically replaced at
`Ready`: the SAME pid (1834326) mapped the new inode, the engine job's argv ran exactly ONCE, the
receipt went `Done`, zero rows were left, and the drain exited normally. The lease does not survive
the exec and that is measured too — without a contender the new image takes it straight back; in a
controlled gap another process took it and the new image then found it held, which is the ordinary
`Contended` exit; and a replacement that cannot be exec'd returns an error with the OLD image still
holding the lease and still working.

**Chosen: the TOP of the frame, before `step_spawns`** — not after `refresh`, which is where I would
have put it. After the refresh leaves a whole pass of old-code work in front of the check:
`step_spawns` advances staging, where a schema read error can become a FINAL refusal
(`spawn_phases.rs`), and a launch rechecks the schedule. The top of the next frame is already
between synchronous operations, so it is the EARLIEST safe point rather than the latest. It cannot
undo a refusal already written and does not make the upgrade atomic with a frame; it shortens the
exposure.

**Draining only.** A broker without `--drain` is a human's own process that keeps its lease on
purpose — `a_broker_without_drain_keeps_the_lease_even_when_asked` — so re-exec'ing it would be a
surprise rather than a service.

**What this does NOT reach, and must not claim to.** A drain already running from an older build
cannot be refreshed by anything: it has no check to run. `install.sh` therefore reports such a
holder and says MANUAL HANDOVER, not "refreshed". A Rust successor could wait for and take that
lease where the registry and socket are known and the old drain speaks the waiter protocol, but a
drain older than that protocol is unreachable by any means short of stopping it.

**Rejected: the installer taking the shared waiter lock** to make the broker stand down. It has no
registry selector, so it could make successive NEW drains stand down for a waiter that never takes
the role; it cannot reach a pre-waiter-protocol drain at all; and `flock(1)` is util-linux, which
macOS does not ship.

**A BROKEN REPLACEMENT IS NOT RETRIED EVERY FRAME (added 2026-12-31, same day).** `refresh_or_log`
returns only on failure and writes TWO lines per attempt, and the check sat on the frame cadence, so
`pmtui-codex` measured 18 attempts — and so 36 lines — in one failed-exec drain, into `pmd.log` for a
pmd-launched broker. (I first wrote that as "inside one 8s drain": the 8.13s was codex's whole
four-case run, not that drain alone.) Asking `replaced` FIRST separates "nothing changed" from "the
exec failed", and only the failure backs off 60s, matching pmd's own drain backoff. The same inode is
retried after that delay on purpose, and codex measured the repair working: a `chmod` fix of the SAME
inode was loaded 60.06s later with engine starts=1, `Done`, zero rows.

**AND THE CHEAP CASE DELAYS NOTHING, which took a second attempt.** My first version made an
unchanged check wait `REFRESH_MS`, on the stated grounds that this "keeps the frame cadence". It does
not: phases advance at `READINESS_GAP_MS`, five times faster. codex replaced the executable while
`Claimed` and polled the receipt against `/proc/PID/exe`: `Staged` at +120ms and `Launching` at
+440ms BOTH ran on the old inode, the new image appearing only at +631ms — which is precisely the
stale-code staging the frame-top check exists to prevent, reintroduced by the delay meant to quieten
it. My test had pinned that 500ms as if it were the contract. An unchanged check now returns `now`,
so the next frame is eligible.

**AND THE EVERY-FRAME CHECK IS MEASURED, NOT ASSUMED.** I had called it cheap twice without a
number, which is the same move that produced the regression above, so I asked. It is ONE metadata
lookup, not the two I kept writing: `build` caches the baseline at startup, and only a DETECTED
replacement goes on to look again. `pmtui-codex` compiled that function optimized and timed the
canonical installed `pmtui` path on local XFS at one call per 100ms over 200 samples — ambient
median/p99 13.02/21.68us, and with two busy workers pinned to the probe's own logical CPU
13.15/17.84us. The loaded p99 is 0.018% of the 100ms frame interval; 500,000 tight calls minus an
empty-loop control came to 3.08us ambient and 3.03us loaded, about 0.003% of one core for a drain at
ten calls a second. That is call latency once scheduled, and does not cover a cold cache, a network
filesystem or macOS — but there is no performance reason to reintroduce a delay.

**All three remaining states are now measured, by codex on merged `12b3cc8`**, using a private COPY
of the broker under the existing `scheduler_server` fixture so the test runner never replaced
itself — four scenarios in 8.13s. Swapped at `Claimed` and at `Staged`: same pid, new inode, exactly
one engine invocation each, `Done`, zero rows. At `Ready` with a non-executable replacement: after
the first `EACCES` the old broker still held the lease, then harvested `Done` with one launch. Under
contention: it exited `Contended` with `Ready` and one launch, and an explicitly started successor
then harvested `Done` with still one launch — which checks durable recovery, not automatic pmd
respawn. The cheap in-process halves are
`a_successor_at_claimed_launches_once`/`a_successor_at_staged_launches_once`, parameterised as codex
suggested, and `next_refresh_attempt_after`, which is the only part of the backoff a runner that
cannot replace itself can reach.

**Consequence, and a caution `pmtui-codex` added.** pmd only replaces a drain conditionally — an
ongoing pmd, a readable registry, a resolvable sibling, outstanding debt, and a 60s backoff; `--once`
exits — so an unclaimed ordinary parent request alone cannot wake a new one. And not every process
that acquires the broker lease is a worker: a short CLI removal can win it and then exit. Acceptance
beyond the `Ready` case still wants a replacement with a request `Claimed`/`Staged`, a competing
dashboard or CLI, and a failed exec retaining work.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

