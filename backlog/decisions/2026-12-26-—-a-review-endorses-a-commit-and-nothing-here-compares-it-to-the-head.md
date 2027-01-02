---
id: decision-265
title: >-
  2026-12-26 — a review endorses a commit, and nothing here compares it to the
  head
date: '2027-01-02T10:59:05Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
Investigated `paperclipai/paperclip` (124k stars, MIT) at the owner's request, for whether its
"team" model improves our coordinator/spawn control. Read-only clone, `4ad16818`. The answer is
mostly no, and the one idea worth keeping is NOT BUILT. Recorded so nobody re-derives it.

**What it does that we do not.** Work is a durable assigned row, and oversight is a state machine on
that row rather than an agent's intention: `buildPendingStagePatch` forces `status = "in_review"` and
reassigns to the participant, `assertExpectedExecutionStageMatch` throws when the actor is no longer
the active reviewer, and `buildChangesRequestedState` returns the row to `returnAssignee`. The
executor is excluded from its own review at every call site of `selectStageParticipant`; when that
empties a stage it either skips a self-only review on `done` or throws `unprocessable`.

**Most of it we already have, for child jobs.** `skills/pmtui-spawn/SKILL.md` already says the author
of the work must not grade it, already binds a checker to the first child's `work.commit`, already
asks for `verdict: pass|fail`, and already forbids reporting the part finished before the verdict is
read.

**THE ACTUAL GAP IS A CONSUMER, NOT A FIELD.** The wrong outcome is a stale endorsement: a checker
passes X, the author pushes Y, and the coordinator copies "review passed" into the merge stop for Y.
Typing `verdict` on the receipt schema prevents none of that — the coordinator is still the one
copying the text. Only a merge view that READS THE RECEIPT ITSELF and compares the assigned review
SHA against the current head can say "pass for X; Y has no review". It still does not certify the
checker's honesty, and it must not block a human merge.

**A CHECKER'S RECEIPT CANNOT NAME WHAT IT REVIEWED.** `committed_tip` (`src/worktree.rs:132-139`)
filters out a HEAD equal to `worktree.base`, and a checker is told to land nothing — so its
`work.commit` is `None` after a CORRECT read-only review. Pairing a verdict with the checker's own
`work.commit` would pair it with nothing. The reviewed SHA has to be bound to the checker request at
DISPATCH and carried to the receipt. This is the detail that kills the obvious implementation, and
it came from `pmtui-codex`, not from me.

**Deferred, deliberately.** Until that consumer exists, write the verdict, the reviewer and both SHAs
into the `merge` stop and link the checker receipt. No schema change.

**Rejected for this product.** The org chart, titles, `reportsTo`, hire requests and budgets are a
different thesis — Paperclip runs a business, we supervise coding sessions. Assignment-triggered
wakeup already comes with dispatching a child. A shared queue file and portable `TEAM.md` packages
solve distribution between people; there is one machine here and no `hosts` configured.

**Two places the upstream docs oversell the mechanism**, so read its spec as intent: the four
documented wake kinds collapse into one `??`-chained boolean in `heartbeat-policy.ts`, and a
self-only review stage is skipped rather than enforced.

**A correction to my own evidence.** I argued this from "I merged #233 and the review came after".
`b1fdad4` is titled "the five rows that break the product, and nine defects three reviews found in
the fixes" — three review rounds preceded that merge. The failure I built the argument on did not
happen that way.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

