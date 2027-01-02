---
id: decision-246
title: 2026-12-23 — a well-formed ledger is not corrupt state
date: '2027-01-02T10:58:40Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
pmd's poison path paused a row with "paused after 3 consecutive tick errors (corrupt state?)". The
state was not corrupt. Measured on this machine, on this very session's row:

> `pmd: agent-manager tick error: load agent-loop ledger for agent-manager: parse
> …/state.json: unknown field \`human_held_for\`, expected one of \`created_at\`, … at line 29`

A working copy wrote `human_held_for`; the installed pmd predates that field. The file was valid
JSON with every required field present. The row still paused — correctly — but the human was told
their state might be corrupt, and the obvious response to that message is to repair or delete it.
Deleting a good ledger loses the conversation id, the report generation and every open stop.

**`deny_unknown_fields` STAYS on `AgentLoopState`, and that is the point.** Tolerating an unknown
field would let an older pmd read a newer one's ledger, silently drop the field, and write the loss
back permanently. Refusing is the safe direction. The precedent is already in this file: `CreateSpec`
is `deny_unknown_fields` so "an older far host refuses a field it cannot honour". The defect was
never the refusal — it was the harness diagnosing a cause it could not see.

**Chosen.** The escalation states the symptom and names the reachable cause without asserting it:
"paused after N consecutive tick errors; if the error names an unknown field, this pmd is older than
the state and needs updating rather than repair". The serde error is appended and already names both
the unknown field and the fields this build expects, so a reader identifies version skew on sight.

**Rejected: classifying the skew in code.** A `ledger_is_from_a_newer_build` probe was written — re-parse
as a plain object, keep only known keys, see if it then parses — and dropped. It needs a hand-maintained
list of every ledger field, which drifts the moment a field is added, and the error text already
carries the whole answer. A wrong claim in one string did not justify a classifier.

`a_ledger_from_a_newer_build_is_not_called_corrupt` builds exactly this shape — a valid ledger plus one
unknown key — and asserts the row still pauses, the field reaches the human, and the word "corrupt"
does not appear. Restoring the old wording fails it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

