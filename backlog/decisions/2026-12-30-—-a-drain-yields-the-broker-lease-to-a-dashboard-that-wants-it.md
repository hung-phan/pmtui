---
id: decision-282
title: 2026-12-30 — a drain yields the broker lease to a dashboard that wants it
date: '2027-01-02T10:59:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** a dashboard that tries to broker and finds the lease held writes
`<registry>.spawn-broker.yield`. A `pmtui broker --drain` reads it once per refresh and exits,
releasing the lease. A broker WITHOUT `--drain` ignores it.

**Why.** Draining alone fixed only the idle case. The lease is taken on the first frame it is free
and HELD FOR THE PROCESS LIFE (`app/spawning.rs`), so a drain harvesting an hour-long scheduled job
blocks a dashboard opened meanwhile, and `d` on that job's row is refused for the length of the run
(`session_ops.rs` takes the same lock to remove a job). That is the half of the owner's request —
"so `d` keeps working" — that "the draining broker that exits when there is nothing left" did not
deliver.

**Why a new signal rather than the existing takeover.** `takeover.rs`'s request is keyed by
`(registry, socket)`, because it hands over the DASHBOARD singleton. Two dashboards on one registry
under different sockets each hold their own singleton and only one can be the broker, so a
socket-keyed request names the wrong thing. This one is keyed by the registry alone, like the lock
it is about. `pmtui-codex` named that mismatch from the source.

**Where it is read, and why only there.** After `refresh`, which is the pass that finishes the
harvest — so the lease is never dropped mid-harvest, nor between a claim and its launch. Those are
the two windows where letting go loses a run, and codex named both. A request that arrives mid-frame
is simply read on the next one.

**Who may ask.** A dashboard only, by its `dashboard_owner_nonce`. Two headless drains that each
asked the other to leave would take turns handing over and neither would do the work.

**Why staleness rather than a liveness probe.** A request carries a pid and a time, and is ignored
after 60 seconds. A dashboard that died mid-request would otherwise stop every later drain for ever.
Probing the pid is worse: a pid is not identity, which is the rule the cleanup attestation already
keeps elsewhere in this product.

**Alternative rejected:** having pmd skip the launch while a dashboard is brokering, to avoid a
drain that starts and exits `Contended` every backoff window during a long job. Testing that means
probing the broker lock, and a momentary hold would race a real broker's acquire; codex also noted
that `--remove` briefly holds the same lock without being a servicing broker, so the probe is
ambiguous in both directions. The cost of the churn is one short-lived process a minute, only while
a job runs with a dashboard open, and that is cheaper than a racy probe.

**Consequence:** a drain can now stop for three reasons, and they are distinct in its exit —
`Drained`, `Contended` and `HandedOver`. Outstanding work is left on disk, where the dashboard
taking over resumes it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

