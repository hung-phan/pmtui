---
id: decision-198
title: >-
  2026-12-20 — a repeat is recognised per decision, and an unidentified record
  is no evidence
date: '2027-01-02T10:57:42Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `DecisionRecord` carries `asked`, one
  [`StopDraft::decision_fingerprint`](../src/worker/result.rs) per entry of `stop_ids`, paired by
  index. A stale report's decision is dropped only when a record that IDENTIFIES its decisions shows
  the stop which asked THAT SAME decision was answered. The identity is a hash of a STRUCTURED
  encoding of everything the worker said: question, options, `context_ref`, reported kind, risk class
  and the typed effect. A record without `asked` suppresses NOTHING.
- **Why** — a human reported escalations with the same context arriving one after another.
  `DecisionRecord.summary` holds only the FIRST escalated question while `stop_ids` holds all of
  them, so a report re-asking the SECOND question matched nothing and escalated again.
- **AND FOUR VERSIONS OF THE FIX HID A NEW DECISION, which is the worse failure.** Each was found by
  an adversarial peer review that reproduced the consequence in a scheduler test — `Monitoring`,
  `open_stops` empty, a request nobody had answered never reaching the human:
  1. Matching the question TEXT per stop: the same wording against `prod-result` instead of
     `staging-result`, offering "publish production" instead of "publish staging", was dropped.
  2. Computing the identity from `OpenStop`: `policy::effective_risk_kind` reduces several drafts to
     one routing kind, so by then the typed effect is gone and an answered ORDINARY publish hid a new
     PRIVILEGED one. Identity is therefore taken from the DRAFT, before routing discards it.
  3. Falling back to `summary` when `asked` is absent: `park_capability_stop` writes a synthetic stop
     whose question comes from a PANE, and its brand-new record read as legacy and suppressed an
     unrelated worker request.
  4. The same fallback comparing `Option<&str>`: `None == None` matched a blank stored question
     against an options-only new request.
- **So the rule is that missing identity means UNKNOWN.** A record written before `asked` existed, or
  by a writer that cannot supply it, is not evidence about any decision — not even about its first,
  whose `summary` proves what was asked but nothing about the choices, context, kind or effect of the
  candidate. Reports predating this change lose suppression, deliberately: one extra prompt is the
  direction this filter must fail in.
- **Rejected** — one `DecisionRecord` per stop, which would have fixed the pairing for free: it
  multiplies `digest.escalated` by the number of stops, changing a number the audit publishes. Also
  rejected: storing the question text, which bypasses the 2,000-character history detail cap at
  `job/events.rs` across up to `DECISIONS_SLICE_MAX` entries and can push the ledger past the doctor's
  read budget; truncating it instead would merge decisions that differ only in a long suffix, which is
  hiding bug 1 by another route. Also rejected: concatenating the identity fields with a delimiter — a
  field value can imitate a boundary, so the encoding is JSON. Also rejected: an equal `context_ref`
  as proof of an equal decision. Also rejected: dedup on reworded text after a nudge, which the
  neighbouring entry deliberately allows, because a live agent rewords what it re-raises.
- **AND ONE CLAIM HERE WAS WRONG.** A first version said the group test also dropped a repeat of the
  FIRST question when only a SIBLING had been answered, and called it a lost escalation. It is not
  reachable: `on_blocked` keeps the run `Blocked` while any stop is unanswered, so that stop stays
  parked in front of the human. Its test passed against the old logic too, which is how the claim was
  caught; it was deleted rather than kept. The review confirmed the withdrawal and warned against
  generalising it to a historical match against a DIFFERENT new decision, which is bug 1.
- **Consequence** — the guarantee is scoped in `docs/SPEC.md` to a report the worker wrote BEFORE the
  product last spoke to it, because that is all `predates_what_we_told_it` covers: a worker that asks
  again after the answer is asking on purpose, and the history is bounded. Four mutations hold the
  rules: the group `summary`, an identity without the effect, an identity of question text only, and
  a first-id-answered fallback each redden their own test and no other.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

