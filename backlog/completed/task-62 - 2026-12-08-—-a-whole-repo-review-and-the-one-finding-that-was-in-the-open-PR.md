---
id: TASK-62
title: 2026-12-08 — a whole-repo review, and the one finding that was in the open PR
status: Done
assignee: []
created_date: '2027-01-02T11:02:00Z'
labels:
  - journal
dependencies: []
ordinal: 62000
workflow_history:
  - at: '2027-01-02T11:02:01Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `session_ops::set_tier` now takes the registry path and, on the Autopilot
direction only, clears `registry.enabled`. `docs/decisions.md` carries the rule and what was
rejected.

**Why** — a review of all ~60k lines of production Rust (eight subsystem reviewers against the
rust-skills ruleset and this file's invariants, then a skeptic that re-read every claim) confirmed
24 findings and rejected 5. One was inside the still-open PR: `m` on a PAUSED remote row reported
"autopilot on" while the far row stayed `enabled: false`, which `Daemon`'s sweep skips before it
reads the tier.

**Evidence** — `cargo fmt`, `cargo clippy -D warnings`, the full suite (1300 + 38 + 1472 + 16,
rc=0), and the coverage gate on the devbox oracle. An existing test had to be reordered because its
setup paused the row and THEN set the dial.

**The other four confirmed bugs, not yet fixed** — an outbox entry whose token is unparseable is
announced by the poll, dropped by the collector, refused by the far `--ack` and re-offered for
ever, costing a blocking ssh ack every poll per host; `write_receipt` is unbounded while
`read_receipt` caps at 64 KiB and `touched` is the uncapped field, so a job that commits enough
files is re-dispatched indefinitely; four hand-rolled `load → mutate → save` registry paths bypass
the write lease; and `message`/`spawn` lack the missing-value flag guard `session_cli` has, so a
swallowed flag becomes the payload.

**Four themes, each with at least three instances** — one surface knows a rule its sibling does
not; a writer and a reader disagree about one bound; an unreadable capture is read as an answer
(all rooted in `capture_tail*` mapping a nonzero exit to `Ok("")`, the same root as two bugs fixed
earlier today); characters counted where columns are meant.

**What the review did NOT do**, in its own words: it ran no tests, used no real tmux and no
coverage run, so every confirmation is static; `app/` yielded 2 findings over 24 files, which may
mean a shallow pass rather than clean code; and test code was not reviewed at all.
<!-- SECTION:FINAL_SUMMARY:END -->
