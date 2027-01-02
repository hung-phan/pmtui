---
id: TASK-201
title: 2026-12-23 — the two smallest real items, and one of them deleted code
status: Done
assignee: []
created_date: '2027-01-02T11:04:20Z'
labels:
  - journal
dependencies: []
ordinal: 201000
workflow_history:
  - at: '2027-01-02T11:04:21Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the first two items after the owner's call that `--forget` is not worth building.
Branch `fix/two-smallest`, on top of #233.

**The probe-timeout bounds are now named for what a timeout MEANS there.** The row blamed an
uncaptured flake and deferred the fix, but its own comment said "only the hang case uses the short
bound" and that was wrong twice: two assertions used it, and the absent-binary case never consumes a
bound at all because `spawn().ok()?` fails with no child to wait for. `ok` is the only assertion that
can FAIL wrongly from a slow exec; `fails` can only pass for the wrong reason; `hangs` and `absent`
cannot be affected. The bounds are `no_timeout` (120s) and `timeout_is_the_answer` (300ms). The row
stays open: the panic was never captured, so which assertion flaked is still unknown, and this makes
the bound choice reviewable rather than claiming a fix.

**The endpoint is now read once per decision, and `row_endpoint` is gone.** Codex noted the cancel
path resolves an endpoint once and looks it up twice more to write receipts. Tracing the rest found
`stage` doing it too. All four callers already held a registry, so every reload was a second read
that could disagree with the first — three of them while writing a receipt recording where the child
ran. With the last caller converted the wrapper was dead, so it is deleted; a wrapper whose doc had
grown a warning telling callers to prefer the other form is better removed than documented.

**What it cost** — a net deletion in `spawn_harvest.rs`. No new tests: the behaviour differs only
when two reads disagree, which is a race a single-threaded test cannot stage, so the suite, coverage
and real-tmux passing unchanged is evidence nothing regressed and NOT evidence the race is closed.

**Follow-ups** — seven backlog rows remain, none of which demands a start on its own merits. #233 is
awaiting its last CI job and a merge decision.

---
<!-- SECTION:FINAL_SUMMARY:END -->
