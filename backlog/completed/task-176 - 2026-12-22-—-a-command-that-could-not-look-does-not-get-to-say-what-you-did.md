---
id: TASK-176
title: 2026-12-22 — a command that could not look does not get to say what you did
status: Done
assignee: []
created_date: '2027-01-02T11:03:55Z'
labels:
  - journal
dependencies: []
ordinal: 176000
workflow_history:
  - at: '2027-01-02T11:03:56Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `run_cancel` (`src/bin/pmtui/spawn_cli.rs`) distinguishes `ErrorKind::NotFound`
from every other read failure. Absent means `invalid_argument`, "this session never asked for X";
anything else means `request_unwritable`, "rerun this command later".

**Why** — with the requests directory unreadable, both the receipt read and `request_file_present`
answered false, so `--cancel` asserted "this session never asked for request X" — a positive claim
about history, from a command that never managed to look. The spawn skill turns that code into
"nothing ran. Fix the argument, then retry with a NEW id" — so a transient permission fault made an
agent abandon the request id and dispatch under a fresh one, which the same skill forbids everywhere
else ("Never make a new id for the same task"). An earlier draft of this entry said the skill tells
the agent to stop and ask a human; that is MILDER than the truth, and an independent review caught
it. Found by an
independent review of the disposition change and recorded as a `docs/review-backlog.md` row; the
comment that row contradicted claimed the caller's own next write covers this, which holds for
discovery, `settle_without_row` and the dispatch form but never for `--cancel`, which has no write.

**`ErrorKind` is the same discriminator the receipt side already uses** — `read_receipt_disposition`
answers `Missing` only when `symlink_metadata` fails, on exactly this reasoning: a read that could
not look is not a reading of absence.

**Evidence** — asserted in `a_request_the_dashboard_could_never_read_or_write_is_refused_by_the_command`,
whose fixture is a FILE where the requests directory belongs (ENOTDIR, not EACCES — both reach the
arm). Making every read failure take the `NotFound` branch kills it. `clippy --all-targets -D
warnings` and the full suite green.

**Follow-ups** — one `#209` row left: a job held in the frame loop keeps its `spawn.jobs` slot, and
`live_child_budget` subtracts `jobs.len()`, so held jobs spend the host-wide child budget.
<!-- SECTION:FINAL_SUMMARY:END -->
