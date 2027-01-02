---
superseded_by: decision-328
updated_date: '2027-01-02T11:35:29Z'
id: decision-322
title: a refusal that says stop a process must have tried asking it first
date: '2027-01-02T11:00:19Z'
status: superseded
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31. `pmtui session --remove` refused a JOB row it could not take the spawn-broker lock for
with `Refusal::Terminal` — exit **1**, "retrying will not help" — and the sentence `Stop it, then
remove again`.

Both halves were wrong. `broker_loop.rs` checks `asked_to_hand_over()` BEFORE it looks at its own
debt, so a `--drain` broker hands the lease over on its next frame whatever it still owes: retrying
is exactly what helps. And the dashboard's `d` had been asking all along, through
`take_broker_role`; only this path refused without asking, because `ask_for_the_broker_lease` was a
method on `App` and the CLI has no dashboard.

**What the wording cost, measured on a live fleet.** The holder was a `pmtui broker --drain` whose
claimed receipt could never go final — its job's tmux server was gone — so it held the lease for
2h30m. The message sent a human to kill it. It was willing to hand over the whole time.

**Chosen.** A free `ask_for_the_broker_lease_at(registry)`, called from the refusal, and
`Refusal::Retryable` (exit **3**). Confirmed against the live fleet: attempt 1 exited 3 with the new
sentence, attempt 2 held the lease.

**AND THE REQUEST NOW CARRIES LIVENESS, not only age.** `pmtui-codex` started two fresh `--drain`
brokers after both requesters had exited and BOTH printed `broker stopped: HandedOver` with the
receipt still `Ready`: a 60-second age window let an ABANDONED marker move an unrelated later
broker. Once `session --remove` writes these too, a request outliving its short-lived CLI process is
the ordinary case rather than the rare one, so `asked_to_hand_over` also requires the requester to
still exist. That is a HINT and never evidence — a pid this process cannot see reads as gone, which
only means the marker is ignored and the asker retries.
→ "proc is a hint about this process, never evidence about another".

**Consequence.** A caller must read exit 3 as "run this again", which `docs/INTERFACES.md` already
defines. Do not turn this back into `Terminal` because one retry failed: the handover takes a frame.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

