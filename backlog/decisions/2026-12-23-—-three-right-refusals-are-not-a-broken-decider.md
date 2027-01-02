---
id: decision-241
title: 2026-12-23 — three right refusals are not a broken decider
date: '2027-01-02T10:58:34Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Reported by the human: "when I am on autopilot, claude sends me something to input, but the
autopilot decider doesn't work on it."** Diagnosed from this machine's own fleet, not from the code.

`~/.config/pmd/pmd.log` holds the whole answer:

> `pmd: session supervisor disabled for start-up: 3 consults in a row were unusable (last: the
> supervisor declined to decide: This question explicitly revisits the human's 2026-10-11 decision
> … it must be answered by the human, not auto-approved.) — low-stakes decisions now escalate
> without a model verdict; this warning is not repeated`

`start-up`'s `state.json` carries `decider_latched: true`, and the log then shows a stream of
`[escalation:Urgent] start-up: 1 decision needs you`. The decider was switched off, so every
decision reached the human unreviewed. That is the reported symptom exactly.

**THE THREE REFUSALS WERE THREE DIFFERENT QUESTIONS.** A coverage-floor choice, a milestone pick, and
an operator-role question the decider declined because a human owns it. `SUPERVISOR_MAX_REFUSALS`'s
own doc comment says the cap "only matters when a human keeps answering 'keep going' into the same
unanswerable decision" — but NOTHING CHECKED THAT IT WAS THE SAME DECISION. A decider correctly
declining three human-owned questions in a row is the decider WORKING, and it switched itself off for
doing its job.

**Chosen, after `pmtui-codex` refuted the first cut twice.**

- **Only a VALID decline is scoped.** `advice_refused` receives two different failures.
  `Refusal::SupervisorRefused` is the decider doing its job, and a run of those means only "stop
  paying to re-ask THIS decision". The other ten variants are a BROKEN REPLY PROTOCOL — no JSON, a
  wrong nonce, an index out of range, control bytes — and a run of those means the output cannot be
  used whatever was asked, so they count unconditionally, exactly as before. The first cut scoped
  everything: `pmtui-codex` measured three consults that all exited 0 with NO JSON counting 1,1,1 and
  never latching, where the old code latched on the third. That was a regression I introduced.
  `three_unusable_replies_still_latch_even_on_three_different_decisions` pins it; forcing
  `scoped = true` fails it.
- **The key is the SEMANTIC identity, not the question text.** Also measured: ONE worker row with an
  identical question and three different option sets latched the question-only key, and so did
  changing `context_ref` alone. The right keys already existed — `StopDraft::decision_fingerprint`
  (options, context, kind, risk, effect), captured at `spawn_advice` because the draft is gone by the
  time a refusal lands, and `PaneDialog::identity_fingerprint` (nearby context, options, mode/class,
  checked set) for a dialog — with a source tag (`m:` / `d:`) so the two can never collide. NOT
  `stop_ids`: those change on every report, so a verbatim re-ask after a human says "keep going"
  would read as a new decision and never accumulate, which is the one case the cap exists for.

`three_refusals_of_different_decisions_do_not_latch_the_session` reproduces the measured shape;
reverting to the unconditional increment fails it.

**The real over-reach survives, and is recorded rather than built.** Even with a perfect key, a third
proper decline of ONE decision still disables the decider for every unrelated decision afterwards.
Suppressing that DECISION rather than the feature is the better shape and needs its own evidence.

**And the latch was invisible.** `latch_off` prints ONE stderr line, once per run, and `pmd doctor`
never mentioned it. It does now, with the reason as its detail.

**What I got wrong, caught by an existing test.** I also tried making the latch per-run — not
inheriting `decider_latched` on load — arguing that `AdviseHealth::warned` is in-memory, so the loud
half of the latch is already per-run and persisting the silent half is incoherent.
`a_nonzero_exit_escalates_and_the_latch_never_falls_back_to_blanket_approval` rebuilds the scheduler
and asserts the latch SURVIVES, and it is right: a restarted daemon that forgot the latch would
consult again and could auto-approve on a transport already proved unusable. Escalating is the safe
side. Reverted.

**Still open, and recorded rather than fixed.** Nothing clears the flag. `note_success` is the only
reset, and a latched decider starts no consult (`supervisor.rs`), so there is no path back — a row
latched once stays latched for its life. The doctor check therefore does NOT promise that a restart
helps; it names `state.json`. A reset verb is a product decision.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

