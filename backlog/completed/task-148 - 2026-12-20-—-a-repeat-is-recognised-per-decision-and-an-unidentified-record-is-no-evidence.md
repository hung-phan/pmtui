---
id: TASK-148
title: >-
  2026-12-20 — a repeat is recognised per decision, and an unidentified record
  is no evidence
status: Done
assignee: []
created_date: '2027-01-02T11:03:26Z'
labels:
  - journal
dependencies: []
ordinal: 148000
workflow_history:
  - at: '2027-01-02T11:03:27Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `DecisionRecord` gains `asked`, one `StopDraft::decision_fingerprint` per stop id
paired by index, hashing a JSON encoding of the question, options, `context_ref`, reported kind, risk
class and typed effect. `marker.rs` drops a stale report's decision only when a record that
identifies its decisions shows the stop which asked that same decision was answered; a record without
`asked` suppresses nothing. Both multi-stop writers supply it from the draft.
`skills/pmtui-worker/SKILL.md` tells a worker to batch the decisions it can answer independently, and
NOT to batch one whose necessity depends on another answer. `docs/SPEC.md` states the batch
guarantee and the scoped no-repeat guarantee.

**Why** — the human reported escalations with the same context arriving one after another. `summary`
records only the FIRST escalated question, so a re-asked SECOND question matched nothing.

**Evidence** — 1375 lib tests, 371 `job_engine`, 33 `skills`; build, fmt, clippy, audit,
repo_contract and install_sh clean. Four mutations each redden their own test and no other: the group
`summary` comparison, an identity without the typed effect, an identity of question text only, and a
first-id-answered fallback.

A PEER REVIEW CAUGHT FOUR VERSIONS OF THIS FIX HIDING A NEW DECISION, each reproduced as a scheduler
test returning `Monitoring` with `open_stops` empty — a request nobody had answered, never reaching
the human. (1) Question text alone: the same wording for `prod-result` with a "publish production"
option was dropped. (2) Identity from `OpenStop`: routing reduces drafts to one kind, so an answered
ORDINARY publish hid a new PRIVILEGED one; identity now comes from the DRAFT. (3) Falling back to
`summary` when `asked` is absent: a synthetic `park_capability_stop` record, whose question comes
from a PANE, suppressed an unrelated worker request. (4) That fallback's `Option<&str>` comparison:
`None == None` matched a blank stored question against an options-only request. Missing identity now
means UNKNOWN, so pre-existing records lose suppression deliberately — one extra prompt is the safe
direction.

ONE OF MY TESTS PASSED FOR THE WRONG REASON and the mutation run exposed it: it seeded history but
never produced a nudge, so `predates_what_we_told_it` was false and the filter never ran. Rewritten
to drive a real escalate-answer-nudge cycle first.

TWO CLAIMS OF MINE WERE WITHDRAWN. The "lost escalation" from a sibling answer is not reachable, and
its test passed against the old logic, so it was deleted. And "12 of 13 answered stops carried index
0" does NOT show batching unreachable — it measures only ANSWERED stops, not every reported batch
size. The review was also right that the gen 39/40 pair the human saw CANNOT be fixed by this change:
each of those reports carried one question and the second was reworded, which the code deliberately
treats as news.

**Follow-ups** — the `advice_queue` path is UNFIXED and the skill cannot reach it, which is why the
human's own episode is not closed by this change. Also open and filed: the situation projection still
quotes only the first historical question, and no real-tmux or dashboard test covers one marker with
two stops answered independently and a single delivery.
<!-- SECTION:FINAL_SUMMARY:END -->
