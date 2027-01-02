---
id: decision-239
title: 2026-12-23 — a mid-word wrap closes the floor too
date: '2027-01-02T10:58:32Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`PaneDialog::authority_text` joins a wrapped question's continuation rows with a SPACE, which
rebuilds a word-boundary wrap and never a mid-word one: ` Shall I pub` / ` lish the change now?`
joins to `Shall I pub lish the change now?`, and `hard_floor_hit_in` finds no `publish`. An
`AutoFlow` session would then answer a publish dialog from the decider instead of escalating it —
the same end state the wrapped-question fix closed, reached by a narrower pane.

**The backlog called this a choice between two wrong answers, and it is not a choice.** Each join is
wrong alone: no space rebuilds the mid-word wrap and welds every word-boundary one
(`…release to the` + `production registry?` gives `theproduction`). But the authority floor is a
ONE-WAY SAFETY GATE that already over-reads on purpose — reading every row rather than the question
alone is the previous entry in this same family — so it takes the UNION. A marker in EITHER
reconstruction closes the gate.

**Chosen.** A separate `PaneDialog::floor_text`, used by the four `hard_floor_hit_in` sites
(`dialog_advice.rs` x2, `stops.rs`, `drive.rs`). `authority_text` is UNCHANGED, because
`dialog_advice.rs:65` hands it to the decider as the consult's question and that has to stay a
sentence someone can act on. `a_mid_word_wrap_still_reaches_the_floor` pins the new case and
`the_union_keeps_a_word_boundary_wrap_readable_to_the_floor` pins the one a no-space swap would have
broken. Collapsing `floor_text` to `authority_text` fails the first.

**Cost, accepted.** The gate can now close on a word no pane ever displayed — `theproduction` is not
a marker, but a weld could manufacture one. That is the safe direction for a floor whose failure mode
is letting a release through, and it needs no pane width, which the row had assumed was the only way
out.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

