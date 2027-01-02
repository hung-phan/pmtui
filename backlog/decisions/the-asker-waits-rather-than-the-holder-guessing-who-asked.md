---
id: decision-328
title: the asker waits, rather than the holder guessing who asked
date: '2027-01-02T11:00:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31, ANSWERING "a refusal that says stop a process must have tried asking it first" (same
day), whose handover was real but whose liveness test was a REGRESSION.

I had the broker check `/proc` for the requester's pid before honouring a yield request, and argued
it was a safe hint because a wrong answer only makes the asker retry. `pmtui-codex` measured that
there is no asker left to retry: a CLI publishes its request and EXITS before the broker next
samples. Four real removals 650ms apart all returned 3 while the holder kept its lease, and it
drained normally once the job was released. Worse, on a host with no `/proc` — macOS — not even a
persistent dashboard could ever satisfy the predicate, so handover stopped existing there. **A
predicate with no progress guarantee is not a hint.**

**Chosen.** The liveness test is gone, and the asker does the waiting: `session --remove` publishes
its request, then takes the lease with `acquire_with_retry` for a bounded window (40 × 100ms, which
has to span FRAMES because a drain yields only after the refresh that finishes a harvest), and
REMOVES its own request either way. On expiry it is still exit 3, which is the documented "run this
again".

That also answers the abandoned-marker problem the liveness test was invented for, and answers it
where it belongs: a request cannot outlive its process if the process takes it back.

**Consequence.** Nothing in the handover path reads `/proc` any more. The bound is a wait, not a
hang: a legitimately busy holder ends as a refusal naming that, and the next attempt asks afresh.

**VERIFIED, AND BOUNDED (2026-12-31).** `pmtui-codex` ran a real CLI against a real `--drain`:
ordinary handover and removal succeeded in 428ms with the marker absent and the row cleared, and
against a deliberately stopped drain the attempt returned 3 after 3908ms with the row retained and
the retry succeeding once the drain was back. So the window is a BUDGET, not a progress guarantee —
40 attempts carry 39 sleeps. Two limits of the single shared marker survive and are retained with
their evidence; the sound fix is a shared-`flock` waiter file rather than any liveness guess.
→ `docs/review-backlog.md`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

