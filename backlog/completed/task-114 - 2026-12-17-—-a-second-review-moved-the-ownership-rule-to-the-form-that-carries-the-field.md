---
id: TASK-114
title: >-
  2026-12-17 — a second review moved the ownership rule to the form that carries
  the field
status: Done
assignee: []
created_date: '2027-01-02T11:02:52Z'
labels:
  - journal
dependencies: []
ordinal: 114000
workflow_history:
  - at: '2027-01-02T11:02:53Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `skills/pmtui-spawn/SKILL.md`: the `work.touched` ownership comparison moved
from step 4 (the dispatch arm) to step 5 (the listing), step 4 now warns that its nested receipt
omits an empty field, the checker's range became
`git diff $(git merge-base HEAD <branch>)..<branch>`, the checkout-refusal claim gained its
condition, and an empty `touched` from an uncommitted child is called out as proving nothing.
`skills/agent-manager-coordinator/SKILL.md`: the branch instruction carries "in a git repository", a
checked part stays in `in_progress`, and the deferred request's placement is unambiguous.
`spawn_status.rs`: `touched_total` takes `max(touched.len())`, and two comments stop claiming more
than the code does. `docs/INTERFACES.md`: no form carries the whole path list, and the cap is named
as a count cap. New: `docs/review-backlog.md` section with the two confirmed-unfixed items. Tests:
`assert_eq!` for the integration commit check, the `queued` wording pinned, the composed-caps path
covered, and a fixture replaced that pinned a shape git cannot produce.

**Why** — the second review ran before the pull request and found the first review's own defect
reproduced one step to the left: the new ownership instruction was added to the arm documenting the
DISPATCH form, whose nested `ReceiptWork` skips four of five fields, so it told an agent to read a
key that is missing on exactly the clean case. It also found `<base>` to be a placeholder no parent
can substitute, because `JobWorktree::base` lives on the row and retirement removes it.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -D
warnings`, the unit suite, 52 skills tests and `tests/repo_contract_test.sh` all clean after the
fixes; the STE100 linter caught a 21-word sentence I wrote and it was split. The integration suite,
coverage gate, audit and install contract were green on the parent commit and re-run after these
edits. Three skill-prose assertions failed on the first pass and were corrected rather than
loosened.

**Follow-ups** — the two items now tracked in `docs/review-backlog.md`. The unlanded candidates and
the two refused ones are unchanged from the entries below.
<!-- SECTION:FINAL_SUMMARY:END -->
