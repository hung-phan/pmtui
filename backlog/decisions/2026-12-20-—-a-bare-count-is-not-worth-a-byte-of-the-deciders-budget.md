---
id: decision-202
title: 2026-12-20 — a bare count is not worth a byte of the decider's budget
date: '2027-01-02T10:57:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `project_situation` keeps quoting `summary` alone. A sibling COUNT was written,
  measured and REVERTED.
- **Why reverted** — the count was decoration with a measured cost. A review built 16 short two-stop
  records against the compiled projection: the old history was 1,877 bytes and still carried an older
  line, "Continue on staging only."; with the suffixes it crossed the 2,048-byte budget and that line
  DISAPPEARED. Newest-first ordering applies only WITHIN the history, and LIVE open stops are
  appended after it, so they can be pushed out too. Against that, no verdict benefit was ever shown:
  two batches with the same first question and the same size produce identical text, the count says
  nothing about what was asked or authorised, and `advise/prompt.rs:46` already tells the decider to
  verify the current choice independently. "The decider believed less had been handled" was an
  unmeasured hypothesis, and the unit test proved formatting rather than any changed verdict.
- **And it would not even have applied evenly**: a two-id escalation whose first stop has no question
  projects an empty string, so an options-only first stop gets no count however many siblings it has.
- **AND THE ROW THAT ASKED FOR THIS WAS WRONG TWICE, both times mine.** It said the other questions
  could be shown "even though `DecisionRecord.asked` now identifies each one" — they cannot, because
  `asked` holds FINGERPRINTS and storing the text would bypass the history detail cap. Then the
  correction over-reached in the other direction: the text is absent from `DecisionRecord`, NOT from
  the product. Per-stop decider runs carry the question and options (`marker.rs:578`,
  `supervisor.rs:192`), capped at 400 characters and 50 runs (`job.rs:457`), and both the audit and
  the decision UI render them.
- **Rejected** — joining those runs back to a `DecisionRecord`: there is no stable `stop_id` join.
  `seq` is the consult sequence, timestamps are not unique, and a skipped run can be written before
  filtering, so any join would be a guess. Also rejected: reading `raw.jsonl`, which is rotated and
  best-effort, and which would put file I/O inside a pure projection.
- **Consequence** — if a decider need is ever DEMONSTRATED, the shape to build is a combined display
  excerpt assembled at WRITE time from the escalation actually retained, sharing one fixed per-record
  text budget, with the identity fingerprints left separate — truncating a DISPLAY does not merge
  decision identity. Not built on speculation.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

