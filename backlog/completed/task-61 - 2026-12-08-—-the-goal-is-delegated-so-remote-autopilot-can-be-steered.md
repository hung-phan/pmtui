---
id: TASK-61
title: 2026-12-08 — the goal is delegated, so remote autopilot can be steered
status: Done
assignee: []
created_date: '2027-01-02T11:01:59Z'
labels:
  - journal
dependencies: []
ordinal: 61000
workflow_history:
  - at: '2027-01-02T11:02:00Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `pmtui session --goal <text>` (`session_ops::set_goal`), and on a remote row the
dashboard's `g` and `m`-into-autopilot now open the ordinary goal composer and delegate the save.
`UiMode::EditingGoal` carries `host`; the overlay title names the machine and the band says the far
goal is not shown; `^X^E` refuses on a far goal; `g`'s keybar chip is no longer local-only. Seven
tests.

**Why** — reported by a human: turning autopilot on for a remote row armed the dial and then gave
no way to enter the goal. `cycle_tier` delegated `--tier autopilot` and returned, skipping the goal
prompt the local path runs first, and `g` refused because `brief.md` was resolved out of THIS
machine's registry. Each half was defensible; together they armed a far session with no direction
and no route to give it one.

**Evidence** — the four `remote_gates` tests that pinned the old behaviour all failed first, which
is how I knew the change was real; each was rewritten to pin the new rule, and the collision test
was STRENGTHENED rather than relaxed — it now drives a real save through the overlay and asserts
the local namesake's `brief.md` is byte-identical afterwards, which is the property the old refusal
bought. Plus `cargo fmt`, `cargo clippy -D warnings`, and the full suite.

**What I did NOT do** — `v` (audit) still refuses on a remote row, which the same human also
reported. It is not the same size of problem: the audit view reads `decider_runs`,
`autopilot_events` and `advice_queue`, which `remote_view` leaves EMPTY because `ProjectView` is
never serialized. Making it work needs a new published projection on the wire, not a gate change,
so it is written up rather than half-built.

**Then a review found the fix was HALF a fix**, and the missing half was the reported bug itself:
nothing checked the far `brief.md` before arming the dial, so `m` + Enter on a remote Standard row
(whose brief is normally empty) still turned autopilot on with no direction — while `AGENTS.md` and
this entry both read as though it could not. `--tier autopilot` now refuses on the owning host,
which is the only machine that can read the file. Four more defects from the same review: the
delegating submit leaked `return_to_board_after_action`, so the NEXT overlay drew the Task Board
behind it; `^X^E` was advertised on a far goal where it can only refuse (chip and key line both);
a dead `refuse_if_remote` was left inside `selected_brief`, which no caller can now reach; and
three of the new tests asserted nothing falsifiable — one passed with `--goal ""` crossing the
wire. The stub now RECORDS every argv to a file, because the delegating submit composes its own
status and overwrote the evidence those tests were reading.

**Follow-ups** — `i`, `e` and `w` still refuse for the same reason `g` used to; none has a
delegated verb yet. A `Mode` conjunct was dropped from the new remote arm because `Mode` has one
variant left. NOT addressed: against a host too old to know `--goal`, `m` into autopilot now fails
where it used to flip the dial — the status shows the far host's own usage error, but nothing reads
exit 2 as "that host needs an update".
<!-- SECTION:FINAL_SUMMARY:END -->
