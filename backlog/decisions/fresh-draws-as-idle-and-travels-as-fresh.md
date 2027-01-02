---
id: decision-350
title: fresh draws as idle, and travels as fresh
date: '2027-01-02T11:00:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-02. The human said it twice: *"i see it but the session is not fresh, so i don't know what it
really means"*, and then *"idle make sense btw, i don't know what fresh mean"*.

THE WORD WAS ANSWERING A DIFFERENT QUESTION FROM THE ONE IT LOOKED LIKE. `fresh` reads as "this
session is new". What it reports is that the harness has nothing in flight — no turn, no wake
pending, no open decision. Two paths produce it (`src/view/agent_loop.rs`): no ledger at all, or a
ledger whose run is `Idle`. So a STANDARD session somebody has worked in all week draws it forever,
because `pmd_drives_row` is false there and pmd skips the whole tick, and nothing ever moves the
ledger. The dashboard's own top bar was already calling these rows `idle` in its count.

**Chosen:** the DRAWN word becomes `idle`. The WIRE word stays `fresh`.

One funnel each, which is why this is a small change rather than a rename. `display::primary_status_label`
is the only caller of `Posture::label` on a render path, and `SessionSummary::state`
(`src/view/summary.rs`) is the only caller on a document path. The new `display::posture_word` sits in
front of the first one.

**The alternative rejected** was renaming the variant's label outright. `Posture::from_label` is how a
remote row is read, and an unknown word falls back to `UNKNOWN_POSTURE`, which is `Running` — so an
older dashboard reading a newer host would draw every quiet far row as busy. The same skew class as
the `at_sod` break, and avoidable for free here.

The session listing's human line goes through the same mapper, so one surface cannot call a row
`idle` while the other calls it `fresh`. Its `state` FIELD is untouched. A word this build does not
know is printed as received rather than guessed, which is what the listing already did.

**Consequence:** two spellings for one state, on purpose, and a consumer must branch on `needs_you`.
`docs/SPEC.md` says so in MUST form now, because the next reader will find the mismatch and take it
for a bug.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

