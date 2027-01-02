---
id: TASK-134
title: 2026-12-18 — the worker skill leads with one per-wake procedure
status: Done
assignee: []
created_date: '2027-01-02T11:03:12Z'
labels:
  - journal
dependencies: []
ordinal: 134000
workflow_history:
  - at: '2027-01-02T11:03:13Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `skills/agent-manager-worker/SKILL.md` rewritten: an eight-step "Each wake, in
this order" first, then reference sections (marker, asking for a decision, not deciding done, slow
work, checkpoint) in short STE sentences. Same rules, same schemas.

**Why** — the human asked for a simpler, easy-to-follow procedure using the ASD-STE100 skill.

**Evidence** — `cargo test --lib skills` 55/55 (every pinned phrase kept); STE lint: no semicolons
or long sentences left, one advisory synonym pair (`terminate` vs a decision `stop`) kept on purpose;
`tests/repo_contract_test.sh` ok; independent meaning-loss review, eleven findings fixed; full suite
green; `PM_NUDGE_JUDGE=1` nudge judge passed on the final text. The integration self-test caught
one pinned phrase the rewrite had capitalized ("keep each wake finite"); restored. The STE lint over
the other four shipped skills found little: the coordinator's split list lost its semicolons;
pmtui-message and pmtui-spawn had no hard findings; the decider's "Check" next to "Verify" was left,
since a decider-skill change needs the decider benchmark and one verb does not earn it.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
