---
id: TASK-255
title: 2026-12-31 — a skill for putting a task on a clock, and a test that it is true
status: Done
assignee: []
created_date: '2027-01-02T11:05:15Z'
labels:
  - journal
dependencies: []
ordinal: 255000
workflow_history:
  - at: '2027-01-02T11:05:16Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`skills/pmtui-schedule/SKILL.md`, the sixth published skill. An agent in a managed session can now
create, retime, disable and remove a scheduled task without being told the surface first.

It teaches the four things the exit codes cannot: `--op-id` is what makes a create idempotent after
a lost ssh reply, `--expect` is what makes an edit refuse to land over somebody else's change,
`--tz-offset` decides the date fields and not only the hour, and a missed occurrence is skipped
rather than stacked up. The last one is a real constraint on what a scheduled task may assume, so
it says plainly: do not write a task that assumes every occurrence ran.

Registered in `src/skills.rs`, added to `install.sh`'s `SKILLS`, and added to `shipped()` in
`src/skills/tests/plain_language.rs`, which holds it to ASD-STE100 alongside the other six.

IT SHIPPED WITH TWO FALSE CLAIMS AND NOTHING CAUGHT THEM. Written against the parser as it stood, it
taught that a `*` field abstains from the day-pair rule and that `5/10` is refused. Five review
rounds then changed both, and the prose stayed as it was, because prose has no compiler.

`src/skills/tests/schedule.rs` reads each cron example OUT of the shipped text and asserts the
behaviour the text claims for it. A quoted line that is edited away fails the test by name, which is
the same convention `plain_language.rs` already uses. Verified by restoring the original `5/10`
sentence: `the_step_example_runs_to_the_top_of_the_field` fails on it.

AND THE SIXTH SKILL BROKE A SILENT COUNT. `tests/repo_contract_test.sh` asserted `skills/` holds
exactly five directories, as a bare `test ... -eq 5` with no message, so CI's `tests` step exited 1
in 34 milliseconds printing nothing, on a branch whose `cargo test` was green. I had run the contract
test on this work exactly once, BEFORE committing the skill, and never again — it is on the required
list and I skipped it. The count now names what to change, and `pmtui-schedule` is in the loop that
checks a published skill stays installable.
<!-- SECTION:FINAL_SUMMARY:END -->
