---
id: TASK-151
title: 2026-12-20 — a typed human-owned effect outranks the risk label
status: Done
assignee: []
created_date: '2027-01-02T11:03:30Z'
labels:
  - journal
dependencies: []
ordinal: 151000
workflow_history:
  - at: '2027-01-02T11:03:30Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/policy.rs` gains `is_worker_uncertainty`, one exhaustive match that
`decide_kind` and `marker.rs` both read. A draft whose effect `requires_human()` is promoted to
`Capability` whenever its kind reports worker uncertainty, with no regard for `risk_class`.

**Why** — WRITING THE SKILL TEXT IS WHAT EXPOSED IT. The promotion was guarded on
`labelled_effective != Hard`, so one draft routed two opposite ways on its label alone: an
`ambiguity` with a `requires_human()` effect escalated when labelled `low` or `medium`, and
auto-flowed under Autopilot when labelled `hard`. A worker marking its strongest concern reached the
human LESS often. The rule could not be documented truthfully because it was not true.

**Evidence** — `a_hard_label_does_not_cancel_a_human_owned_effect` drives all three labels and
asserts the parked kind. Mutation-verified: restoring the `!= Hard` guard reddens it. 1377 lib tests
pass. The first version of the fix promoted EVERY `requires_human()` draft and broke four tests by
turning a `publish` into a `Capability`, which is how the scope was found.

A PEER CONFIRMED THE SCOPE and raised one precision point, applied: the skill's drift test iterated
its OWN hand-written list of the eight kinds, so a ninth added to the production match could have
passed it unnamed. `StopKind::ALL` now lives beside the enum with an exhaustive guard, and the test
reads it. Measured: a ninth variant fails to compile in `pmstate` and in `policy`.

**Follow-ups** — none for this entry.
<!-- SECTION:FINAL_SUMMARY:END -->
