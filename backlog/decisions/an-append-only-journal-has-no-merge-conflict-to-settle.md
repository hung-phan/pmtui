---
id: decision-337
title: an append-only journal has no merge conflict to settle
date: '2027-01-02T11:00:39Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, after four of them in one day — and one resolution that emptied both files.

**The shape of the problem.** `docs/decisions.md` and `docs/progress.md` are ordered NEWEST FIRST
by their own charters, so every pull request that adds an entry adds it at the same offset and
collides with every other one that did. Four resolutions landed in a single day (#302, #303, #304
and the macOS branch), each mechanically identical: keep both blocks, newest first.

There was never a disagreement for a human to settle. Both charters forbid rewriting a landed
entry, so the only thing either side can have done is INSERT — which is exactly the case git's
`union` driver is for.

**Chosen.** `.gitattributes` marks both files `merge=union`. Both sides are kept, no markers are
written, and the newest-first order survives because each side inserted at the top.

**MEASURED, in a scratch repository reproducing the real collision** — two branches each inserting a
new entry above the same existing one. Union merged them cleanly with both entries present and in
order, where the default driver conflicts.

**AND IT ONLY APPLIES ONCE THE BRANCH HAS `.gitattributes`.** Git reads merge attributes from the
CURRENT branch, so a branch that forked from `main` BEFORE this file existed merges with the default
driver and conflicts as before — measured immediately, on the first branch to merge main after the
driver landed, which committed live conflict markers into this very file because `grep` was run
before the resolution rather than after. Rebase such a branch, or resolve by hand that once.

**LIMIT, STATED: it drops the blank line before an incoming heading.** The merged text reads
`main body` immediately followed by `## SIDE entry`, which markdown wants a blank line between. So a
merge that used this driver needs that ONE seam tidied; that is the whole cost, and it is not data
loss.

**Why this rather than more care.** The resolution that emptied both journals used
`open(p, 'w')` inside a comprehension reading the same path — the write truncates before the read —
and deleted 10,916 lines of one file and 8,185 of the other. It was caught by `wc -l`, reset rather
than patched on top, and nothing was pushed. But the lesson is not "be careful with one-liners": it
is that a mechanical resolution performed by hand four times a day is a resolution that should not
be performed by hand at all.

---

**AND IT DROPS A SEPARATOR SILENTLY, WHICH IS WORSE THAN A CONFLICT.** Measured 2027-01-01 on
`docs/decisions.md`: where two branches each insert a new entry at the TOP anchor, the union result
ran one entry straight into the next with neither the blank line nor the `---` between them. Seven
headings on `main` had lost theirs this way before anybody noticed, because a union merge does not
stop and leaves no marker. A conflict at least makes you look. The Mac session caught one instance
by eye; a scan of the whole newest-first section found the other six. Check the separators after any
journal merge — `grep -c '^---' docs/decisions.md` against the heading count is enough.

**AND GITHUB DOES NOT APPLY THE DRIVER, which makes a local merge MANDATORY rather than tidy.**
Measured 2027-01-01 on PR #310: GitHub refused it with "Pull Request has merge conflicts" on both
journals, and a local `git merge origin/main` on the SAME two commits — from a branch that does have
`.gitattributes` — resolved both with zero conflict markers. The merge button runs its own
three-way merge and the repository's merge attributes are not in it. So a PR that touches either
journal has to have main merged INTO IT, locally, by whoever merges it. Neither the union driver nor
a green CI run removes that step.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

