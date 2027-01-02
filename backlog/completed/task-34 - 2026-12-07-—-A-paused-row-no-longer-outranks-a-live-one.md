---
id: TASK-34
title: 2026-12-07 — A paused row no longer outranks a live one
status: Done
assignee: []
created_date: '2027-01-02T11:01:32Z'
labels:
  - journal
dependencies: []
ordinal: 34000
workflow_history:
  - at: '2027-01-02T11:01:33Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `row_order` gained an ENABLED key between needs-attention and activity, so inside
a machine the order is: waiting on you, then running, then paused — each tier newest-active first.
The test is `enabled`, not `row_wants_you`, so a row paused mid-question is not lifted back up.

**Why** — seen on the real fleet: activity alone put a session paused a week ago above a live one
that last moved a month ago, which reads as a ranking of attention while `paused` means nothing is
going to move it again. The human was asked rather than told — the request was "organize by last
active", needs-attention-first was already one deviation, and a second one is theirs to make.

**Evidence** — a test pins all three tiers and was checked by removing the key; it fails with "a
paused row must not outrank a live one on activity alone". THE LIVE RENDER CANNOT DEMONSTRATE IT:
that fleet holds one live session, which is needy and so first regardless, and nine paused ones that
keep their activity order among themselves. The unit test is the evidence here, not a capture.

**A review before the merge found that the tiers describe ROOTS, not rows.** `push_descendants`
emits a root's children straight after it with no tier test, so the sink places a row's root and the
subtree follows: measured in-repo, a needy child of a PAUSED parent goes from second to LAST in its
machine, which defeats what the previous entry calls the whole implementation of "a row a human must
act on is never one they must go looking for". Reachable by pausing a coordinator whose children
still run, since a pause does not cascade. Taken to the human rather than shipped quietly; the
answer was "a child belongs with its parent, and the status bar still counts the needy one", so
lineage stays the stronger rule and both that case and its mirror are pinned as tests.

The same review found I had credited this key with a property it does not deliver, in FIVE places
including a `Rejected` paragraph describing an alternative that is a byte-for-byte duplicate of
key 1. Pause authority over a frozen question comes from key 1's own `enabled` conjunct. That
mattered under this repo's own rule: the next reader would have been told key 2 was load-bearing and
left key 1 alone on that basis. `docs/GUIDE.md` was also missed entirely and its sample frame showed
an order the product cannot produce (`offline` is an ENABLED row, so it sorts above a paused one).

**Follow-ups** — none. Separately: `cargo` on this laptop was broken mid-change by a homebrew
`llhttp` 9.4→9.5 move that left `libgit2` without the dylib name it was built against; the human was
updating cargo and it resolved on retry. Nothing was reinstalled from here.

---
<!-- SECTION:FINAL_SUMMARY:END -->
