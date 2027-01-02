---
id: decision-240
title: 2026-12-23 — three backlog rows were decisions, not defects
date: '2027-01-02T10:58:33Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Closing a backlog row by DECIDING it, not by patching it. Each of these had every mechanical route
already refuted in its own text, so leaving them open invited a later agent to rebuild something
that was measured wrong.

**A mixed report still asks twice, and that is the chosen trade.** Human-owned stops park first;
once answered, `stops.rs:170` schedules a decider review of the ordinary siblings without waking the
worker, so a sibling the decider cannot settle escalates afterwards as its own park. Batching them
into one interruption requires escalating those siblings ALONGSIDE the human-owned stops — which
means never consulting the decider for any sibling of a human-owned stop. The human chose to KEEP
THE DECIDER REVIEW (2026-12-23) and accept the second question: an auto-settled sibling is worth more
than a saved interruption. Do not "fix" the second park; it is the price of the first.

**A multi-stop escalation's later questions stay out of the decider's situation.** `project_situation`
quotes `DecisionRecord.summary`, the FIRST question only. All three obvious routes are refuted and
two were built: rendering the rest from `asked` bypasses the 2,000-character history detail cap
(`asked` holds fingerprints); a bare sibling count was built and REVERTED after a review measured it
pushing a real context line out of the 2,048-byte situation budget for no verdict benefit; and the
per-stop decider runs cannot be joined back to a `DecisionRecord` — no stable `stop_id` join, `seq`
is the consult sequence, and timestamps are not unique. What remains — a combined display excerpt
built at WRITE time against one fixed per-record budget — is gated on a decider need NOBODY HAS
DEMONSTRATED. It stays unbuilt until a verdict is shown to turn on it.

**The UI gallery's 78-column floor is a harness limit, and the product is correct.** The harness
drives real keys and asserts the text each surface shows; a narrow card sheds the `Restart` chip the
test clicks while the keybar still offers `r` key-only, so the ACTION stays reachable and only the
click target goes. Running below 78 columns would mean deciding, for about fourteen surfaces, what
the correct narrow rendering is — that is UI design work, not test plumbing, and conditioning the
first stage made a second fail at once. The human chose to KEEP THE DOCUMENTED FLOOR (2026-12-23).
`pmtui-ui-testing` already states it with the exact measurements: 76 columns fails and 78 passes at
either height. Do not reopen this as a mechanical fix.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

