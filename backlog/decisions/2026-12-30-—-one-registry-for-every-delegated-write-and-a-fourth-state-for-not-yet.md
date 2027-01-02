---
id: decision-296
title: >-
  2026-12-30 — one registry for every delegated write, and a fourth state for
  "not yet"
date: '2027-01-02T10:59:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** the in-flight write registry moved from `ScheduleView` to `App::sending_writes`, keyed by
the `WriteKey::kind` the type already carried, and `drain_sent_schedules` became `drain_sent_writes`
with one per-kind tail. `Delegation` gained `Dispatched`. The verbs whose answer ONLY REPORTS —
`--rename`, `--cadence`, `--directive`, `--rescind-directive` — now go through `dispatch_for_id`.

**Evidence:** the 40.2s freeze measured for the Scheduler in "a delegated write runs off the render
thread, under a key" (2026-12-30) is reachable from ELEVEN call sites sharing `delegate_for_id`, not
the two this was scoped as. `WriteKey::kind`'s own doc already said the other verbs get a kind each as
they move — but the MAP holding them lived on `ScheduleView`, so the next family would have needed a
second map, a second drain, a second duplicate-gate and a second place to get "an answer reports
exactly once" wrong. The move landed as its own commit and changed no test.

**Alternative rejected:** reusing `Sent` for a dispatched verb. A caller that reads "sent" as "it
happened" would decorate a status, drop a row or chain a second write on a verb that has not run yet
— the same trap `Delivered::Dispatched` exists for. The compiler found the one exhaustive `match`
immediately: `remove`, which now spells out that a DISPATCHED removal must not clear the draft,
against the day it moves.

**The drain does NOT re-read the board for a session verb,** and a test caught the attempt. The
inline path says why and it is measured: "the row is LEFT ALONE until the next poll. Dropping the
reading to force a re-read was reverted: it made every row from that host vanish for seconds, which
reads as a session that ended." A session verb's change is on the FAR host, so a local read cannot
show it; the fleet poll is what does.

**The local receipt sentences are gone on purpose.** `--directive` and `--rescind-directive` composed
"directive set on devbox" HERE and then also printed the far host's own detail. Composing it here
after a dispatch would report a write that has not run; the far host words it anyway.

**The shutdown report covers BOTH registries.** `report_sends_at_exit` read only the message map, so
a `--rename` or `--directive` in flight at `q` reported nothing at all, answered or pending — the
second registry was simply missed when it was added. Found by `pmtui-codex`.

**And a parsed session answer names the host,** for the reason the `--message` success arm already
does: two hosts can each hold an `alpha` labelled the same way, `record_status` drops a repeat of the
newest line, and two identical details collapsed into one. The same miss, repeated one surface later.

**Consequence:** four of the eleven still run inline because their callers BRANCH on the answer —
`remove` drops a row and a draft, `restart` and `fork` act on a pane, and the goal-then-tier pair
chains a second write on the first's confirmed success (`app/prompts.rs`). Those need the answer in
hand, so each moves with its own sequencing decision. The contract they will depend on is pinned now
by `a_dispatched_verb_says_dispatched_and_refuses_a_second_one`, because none of the converted verbs
branch and so nothing else in the suite can tell `Dispatched` from `Sent` — a mutation proved exactly
that before the test existed.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

