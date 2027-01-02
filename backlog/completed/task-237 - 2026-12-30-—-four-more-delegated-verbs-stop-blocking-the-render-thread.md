---
id: TASK-237
title: 2026-12-30 — four more delegated verbs stop blocking the render thread
status: Done
assignee: []
created_date: '2027-01-02T11:04:57Z'
labels:
  - journal
dependencies: []
ordinal: 237000
workflow_history:
  - at: '2027-01-02T11:04:58Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `App::sending_writes` holds every dispatched delegated write, of every kind;
`drain_sent_writes` collects them; `Delegation::Dispatched` says "handed over, not yet answered"; and
`--rename`, `--cadence`, `--directive` and `--rescind-directive` dispatch through `dispatch_for_id`.

**Why** — the freeze #260 measured at 40.2s is reachable from eleven call sites, not the two I said it
was. I reported that correction before starting.

**Evidence** — the registry move landed as its own commit and changed no test (1919 before and
after). Three mutations, each killed by its own test: answering `Sent` instead of `Dispatched`,
dropping the duplicate gate, and prefixing a session answer the way a schedule's is prefixed. The
first of those SURVIVED until a test was written for it — nothing branched on the difference yet,
which is the gap the test now closes. A fourth attempt, having the drain re-read the board, was
reverted because a test caught it contradicting a measured decision on the inline path.

**Reviewed by `pmtui-codex`, which found three defects this change introduced** — an inline `--fork`
overtaking a dispatched `--directive`, so the child inherited the replaced instruction; an immediate
refusal closing the directive and rename fields and discarding the typed text; and
`report_sends_at_exit` reading only the message registry, so a dispatched verb in flight at `q`
reported nothing. All three fixed with their own tests, plus the host added to a parsed session answer
— the same miss it had already found on `--message`.

**Follow-ups** — four verbs still inline because their callers branch on the answer: `remove`,
`restart`, `fork`, and the goal-then-tier pair. `pmtui-codex` specified the goal-then-tier shape:
capture target, registry, socket and id ONCE, run both stages in one worker under one session slot
through to the final answer, tier only after confirmed goal success for a non-empty goal, preserve the
empty-goal and affirmative-compatibility paths, and report the goal saved separately if the tier write
fails or is unknown. Also a new backlog row for a Linux flake this surfaced.
<!-- SECTION:FINAL_SUMMARY:END -->
