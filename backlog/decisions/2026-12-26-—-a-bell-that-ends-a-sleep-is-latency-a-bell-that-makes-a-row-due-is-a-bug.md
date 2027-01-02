---
id: decision-266
title: >-
  2026-12-26 — a bell that ends a sleep is latency, a bell that makes a row due
  is a bug
date: '2027-01-02T10:59:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Investigated `kunchenguid/firstmate` (9.8k stars, MIT, "Talk to one agent. Ship with a crew.") at the
owner's request, for whether its zero-token event-driven watcher improves our wake model. The answer
is that almost none of it applies here, and the one part that does is not a watcher.

**WE HAVE NO LONG SLEEP TO INTERRUPT.** `pmd` sweeps every `tick_ms`, default 500
(`src/bin/pmd.rs:123`, loop at `:516`/`:533`). `fm-watch.sh` polls at `FM_POLL`, default 15s, which
is 30x slower — which is WHY firstmate needs a doorbell and a native event stream, and why neither
buys us anything. The latency that matters here is the worker cadence instead: `CADENCE_MIN_S` 60 and
`DEFAULT_CADENCE_S` 300 (`src/job_engine/nudge.rs:24,51`).

**THE DISTINCTION THAT DECIDES IT**, from `pmtui-codex`: a bell that only ends the daemon sleep
early, coalesces, and runs the unchanged due checks changes LATENCY. A bell that makes a row DUE
changes BEHAVIOUR, and a periodic poll cannot undo an early nudge.

**The concrete bug in the behaviour version.** A worker owes a report; its Stop hook appends a byte.
Read that byte as a human Wake and `job_engine/mod.rs:541-547` clears `nudged_at_seq` and
`nudged_at_report_generation` — the report-debt watermark is forgotten BEFORE the report arrives.
Human turns share that hook, so the byte says a turn ended, not that anything awaits the worker.

**AND WE HAVE ALREADY BEEN BITTEN BY THIS.** The mid-cadence fast path at `mod.rs:571-582` exists for
exactly this shape and is deliberately DISPOSER-ONLY: "the daemon sweeps every 500ms, so falling into
the full nudge path here would collapse the cadence — regression I1". Anyone proposing an
event-driven nudge is re-proposing I1.

**What is worth building, and it is not a watcher.** Wake a coordinator ONLY when a named job's
previously unseen TERMINAL receipt lands. Detect it through the sweep that already runs; coalesce by
parent; deliver at the next safe opportunity; preserve the human, Standard, blocked, report-debt and
idle-confirmation gates; advance the collection deadline ONCE, not on every sweep while a final
receipt sits unread. Keep cadence as the reconciliation backstop. No signal file, no native event
stream, no general Stop-hook wake. The payoff is minutes: a coordinator at the default 300s cadence
learns at second 300 about a child that finished at second 1.

**The one transferable principle.** In `fm-watch.sh` the fast paths are purely an optimisation over a
poll that is never removed — `:4095` calls it "the permanent fail-closed backstop" and says the event
paths "only ever SHORTEN latency; it can never drop an escalation". Layer 3 even falls back to the
blind sleep when its own event path is "proven unreliable this process". Events carry latency, never
correctness.

**Do not import its classifier.** The complexity in that file is not in the waiting — the doorbell is
about 30 lines — it is in deciding whether a detected wake is actionable: one paragraph of roughly
fifteen nested conditions behind `config/finished-parked-stale-bound`,
`config/wedge-defer-worker-wait`, `config/wedge-defer-parked-gate`, `config/wedge-defer-validating`,
`config/paused-recheck-silent` and `config/progress-sweep`. Separable concerns; we want neither, but
for different reasons.

**Also settled: we already have the hierarchy.** `pmtui-spawn/SKILL.md:65` — "A job cannot spawn. A
session can, at any depth." firstmate's tree is captain -> firstmate -> crewmate leaf, plus optional
secondmates. Ours is deeper. What it has that we do not is a conversational FRONT DOOR over the
fleet (`/ahoy`, `/bearings`, `/afk`, `/quiet`), not a deeper mechanism.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

