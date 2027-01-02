---
id: decision-201
title: 2026-12-20 — a typed human-owned effect outranks the risk label
date: '2027-01-02T10:57:45Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — a draft whose effect `requires_human()` is promoted to `StopKind::Capability`
  whenever its kind reports worker uncertainty, with no regard for `risk_class`. The promotion is
  scoped by `policy::is_worker_uncertainty`, one exhaustive match that `decide_kind` reads too.
- **Why** — the promotion was guarded on `labelled_effective != Hard`, so ONE draft routed two
  opposite ways on its label alone. An `ambiguity` carrying a `requires_human()` effect became
  `Capability` and escalated when labelled `low` or `medium`, and kept the uncertainty kind when
  labelled `hard` — which `decide_kind` AUTO-FLOWS under Autopilot. A worker that marked its
  STRONGEST concern therefore reached the human LESS often, which inverts what the label is for. The
  effect axes state that an action needs human authority; a risk label is evidence, not a veto.
- **Found by a peer review of documentation.** Writing down which kinds reach a human is what
  exposed it: the rule could not be stated truthfully, because it was not true.
- **Rejected** — promoting EVERY `requires_human()` draft, which was the first fix and broke four
  tests: a `publish` draft became `Capability`, replacing a specific request with a vague one. The
  five human-owned kinds already force Hard and need no promotion. Also rejected: making a
  Hard-labelled `ambiguity` escalate instead, which would remove the Autopilot review the tier exists
  to provide for ordinary uncertainty.
- **Consequence** — ordinary uncertainty with no human-owned effect still auto-flows under Autopilot.
  A human-owned kind KEEPS its specific kind: the five already force Hard on both tiers at every
  label, and promoting one would only replace "publish" with the vaguer "capability", while the typed
  effect still reaches the decider-skip audit and the draft fingerprint.
  `is_worker_uncertainty` matches exhaustively, so a new `StopKind` fails to compile until someone
  decides which side it is on, and the skill's own drift test reads the same function and the same
  `StopKind::ALL`. A review noted that a HAND-WRITTEN list in that test would have let a ninth kind
  pass it even after production forced the classification, so the enumeration is now shared and
  guarded beside the enum; measured, a ninth variant fails to compile in `pmstate` and in `policy`. No
  `docs/decisions.md` entry justified the `!= Hard` clause; it arrived with the initial import.
  Mutation-verified: restoring the guard reddens
  `a_hard_label_does_not_cancel_a_human_owned_effect`, which drives all three labels.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

