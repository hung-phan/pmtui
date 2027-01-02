---
id: TASK-207
title: 2026-12-26 — the guide teaches the coordinator report a reader now sees
status: Done
assignee: []
created_date: '2027-01-02T11:04:26Z'
labels:
  - journal
dependencies: []
ordinal: 207000
workflow_history:
  - at: '2027-01-02T11:04:27Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/GUIDE.md` gains what a coordinator's report means, since that report changed
shape in v0.4.12: the status line names the blocker holding the goal, `v` gives each child's state,
and the checkpoint holds the queue. It also says the coordinator must not invent an order, where a
child's evidence lives and how to read it, and that a child ASSERTS its evidence while git supplies
the branch and commit. The skill table gains an "It applies when" column and says how to make a
coordinator at all. `README.md` gains the release-pinned `npx skills add` form and a pointer into
the guide.

**Why** — v0.4.12 changed what a human reads on a coordinator's status line, and no document said so.
The guide's coordinator section predated the change, and nothing told a reader that a job answers
evidence or how to reach it.

**Evidence** —

- `cargo test` 3246 passed, `tests/repo_contract_test.sh` ok.
- The `README.md` link resolves: `docs/GUIDE.md:392` is `## Work with jobs and peers`.
- I nearly "fixed" README's claim of FOUR skills to five. `skills/pmtui-decider/SKILL.md` carries
  `metadata.internal: true`, so four is the count a user installs and the README was right.

**Follow-ups** — whether `npx skills add` installs `pmtui-decider` despite `internal: true` is
unchecked. If it does, the uninstall lines at `README.md` and `docs/GUIDE.md` leave that folder
behind, because both name only the four.
<!-- SECTION:FINAL_SUMMARY:END -->
