---
id: TASK-115
title: 2026-12-18 — both review-backlog items land, found and checked by a conductor
status: Done
assignee: []
created_date: '2027-01-02T11:02:53Z'
labels:
  - journal
dependencies: []
ordinal: 115000
workflow_history:
  - at: '2027-01-02T11:02:54Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — cherry-picked two child-job branches onto main: `pm/pmtui-2-0e29d914` makes
`src/skills/tests/plain_language.rs` scan a list item's continuation lines, and
`pm/pmtui-3-ea581271` adds a `detail` key to the `spawn --json` envelope through a shared
`pending_detail`, so the plain and JSON wordings cannot drift. This commit adds the
`docs/decisions.md` entry the first branch lacked, and DELETES the whole "confirmed by review,
unfixed (2026-12-17)" section of `docs/review-backlog.md`, both of whose rows these two branches
fix — that file's rule is tick and delete, not tick and keep. It also records a new backlog row
found by dogfooding: a non-terminal receipt whose row is gone says `ready` for ever.

**Why** — a real conductor session did this work. It was created with `pmtui session --create` on
Autopilot at a 300s cadence, loaded `agent-manager-coordinator`, `pmtui-spawn` and
`agent-manager-worker` by itself, read `docs/review-backlog.md`, and dispatched one child job per
item. A third child then CHECKED both branches under the rule this repo shipped a day earlier: the
author of a part does not grade it, and the checker reads the branch with
`git diff $(git merge-base HEAD <branch>)..<branch>`. It returned `verdict: fail` on documentation
alone, which is why this commit exists in the shape it does.

**Evidence** — the conductor's own `spawn --status --json` named both branches, both commits and
both `touched` lists, which is exactly the capability #141 added and which was impossible the day
before. The checker's verification is quoted in the decisions entry. Local gates re-run on the
cherry-picked tree.

**Follow-ups** — the orphan-receipt row now in `docs/review-backlog.md`. Two product gaps the
dogfood exposed and nobody has filed yet: a conductor on a host with pmd but NO dashboard dispatches
into a void, because the spawn broker lives in the dashboard; and a remote dashboard cannot see a far
host's child jobs at all, because `message --list` filters them and `remote/view.rs` hard-codes
`job: false` — one listing is answering both "who can I message" and "what is on that machine".
<!-- SECTION:FINAL_SUMMARY:END -->
