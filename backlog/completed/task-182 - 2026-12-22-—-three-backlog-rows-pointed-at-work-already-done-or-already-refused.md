---
id: TASK-182
title: >-
  2026-12-22 — three backlog rows pointed at work already done or already
  refused
status: Done
assignee: []
created_date: '2027-01-02T11:04:01Z'
labels:
  - journal
dependencies: []
ordinal: 182000
workflow_history:
  - at: '2027-01-02T11:04:02Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `docs/review-backlog.md` only. No code, no tests.

**Why** — going down the rows in order, verifying each claim against today's code before acting on
it, three rows turned out to send the next reader somewhere wrong. None of the three was visible
from reading the row alone.

- **chat children have no recorded incarnation.** Its `Fix` was verbatim the design that was written,
  reviewed and REFUSED this same day — `launch_interactive` reporting the identity the way
  `spawn_step` does. Acting on it would have cost someone the whole cycle: design, review,
  refutation. The row now carries the refusal, the three `LaunchKind::Job` gates that caused it, and
  the `AlreadyAlive` trap that survives it. Its CLAIM still stands and is marked as standing: `d`,
  `remove` and restart do operate on chat children; they are human verbs that do not read `Attested`,
  which is exactly why a true claim did not make the fix right.
- **manual removal routes around the identity rule.** Half of its claim had gone stale under my own
  change: "ignores `terminate`'s result" was fixed by "a kill that failed stops the removal". Noted —
  together with why that does NOT close the row, because in the measured case the replacement server
  answered `kill-session` perfectly well, so a kill aimed at the wrong server SUCCEEDS and there is no
  `Err` to refuse on. The remainder is the whole of it: a socket name is not an incarnation.
- **a launched row nothing can place cannot be removed at all.** Its fix is the forget verb, which is
  now designed and marked NOT BUILDABLE behind five gates. A reader would have started building it
  unaware. The row now points at the spec first.

**Evidence** — two more rows were read and correctly left alone, which is the other half of the
exercise. The held-seat budget row's claim is accurate — the frame hold at `spawning.rs:641` emits a
`note_once` and nothing else, while the discovery hold has a count and a status line — but the row's
own guidance says not to act until a frame-held job is seen in use, and it has not been.
`settle_without_row`'s unpinned arms are explicitly "Fix — none planned". Neither got a "still true"
annotation: adding confirmation noise to a well-written row is thoroughness for its own sake.

`bash tests/repo_contract_test.sh` ok. No `cargo` gate beyond that: no source, test or skill file
changed, and the one thing that would have needed it — a `.claude/skills/**/SKILL.md` edit — is not
part of this.

**Follow-ups** — 32 rows remain open. The pattern worth carrying: the backlog's CLAIMS are mostly
accurate, but their stated FIXES go stale, because a fix is a plan about the future and a claim is an
observation about the past.
<!-- SECTION:FINAL_SUMMARY:END -->
