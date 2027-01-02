---
id: decision-243
title: 2026-12-23 — a latched decider earns one probe, not a reprieve
date: '2027-01-02T10:58:37Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
The decider latch had NO RESET. `note_success` is the only thing that clears the streaks, and
`spawn_advice` starts no consult while latched — so a latched row could never earn the verdict that
would turn it back on. The flag is persisted, so a restart did not help either. Measured on this
machine's own fleet: `start-up` carried `decider_latched: true` while every later decision escalated
unreviewed, and the only way out was editing `state.json` by hand. The human hit this and reported
it as "the autopilot decider doesn't work on it".

**Rejected first, and the test was right to refuse it.** Dropping the persistence — not inheriting
`decider_latched` on load — argued from `AdviseHealth::warned` being in-memory, so the LOUD half of
the latch is already per-run and persisting the silent half is incoherent.
`a_nonzero_exit_escalates_and_the_latch_never_falls_back_to_blanket_approval` rebuilds the scheduler
and asserts the latch SURVIVES: a restarted daemon that forgot it could consult again and auto-approve
on a transport already proved unusable. Escalating is the safe side.

**Chosen: a time-gated probe, which is not the same thing.** `decider_latched_at` records when the
latch went on, persisted beside the flag so the cooldown does NOT restart with the process — without
that, a pmd that restarts often probes on every start, which is exactly the refused behaviour.
After `SUPERVISOR_LATCH_COOLDOWN_S` (3600) a latched row may spend ONE probe consult. The probe is an
ORDINARY consult through the existing grant, floor and nonce checks; nothing is assumed. A failure
re-latches with a fresh clock, so a permanently broken transport costs one consult an hour rather
than one per decision. Only a usable verdict turns the decider back on, through `note_success`, which
now clears `latched`, `latched_at`, `reason` and `warned` together.

`a_latched_decider_earns_one_probe_after_the_cooldown_and_recovers_on_a_verdict` pins all three
parts: no consult one second BEFORE the cooldown, exactly one consult after it, and a usable verdict
clearing the latch in memory AND in the ledger. Forcing `probing = false` fails it.

**What this does not fix.** A row latched by a build before this one has no `decider_latched_at`, so
`probe_is_due` is false and it stays latched until a human clears `decider_latched` in `state.json` —
which is what `pmd doctor` now tells them. Backfilling a missing timestamp to "now" on load was
rejected: it would hand every pre-existing latch a probe at the moment of upgrade, which is the
forget-on-restart behaviour under another name.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

