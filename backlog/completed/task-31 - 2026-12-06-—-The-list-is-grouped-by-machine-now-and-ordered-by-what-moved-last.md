---
id: TASK-31
title: >-
  2026-12-06 — The list is grouped by machine now, and ordered by what moved
  last
status: Done
assignee: []
created_date: '2027-01-02T11:01:29Z'
labels:
  - journal
dependencies: []
ordinal: 31000
workflow_history:
  - at: '2027-01-02T11:01:30Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a section of the SESSIONS list is the machine a session runs on: this one first,
then each host by name. Inside a section rows run most-recently-active first, never-reported last.
The four urgency sections (`NEEDS YOU / AUTOPILOT / STANDARD / PAUSED / OFFLINE`) are gone; state is
carried by the row's own word and hue plus a `· N need you` count on the machine's header. The host
is named in three non-overlapping places: that header, the preview head of the selected row, and any
overlay that acts on the session.

**Why** — asked for after running a ten-session fleet on one devbox. The urgency sections scattered
one machine's sessions across all four and answered "what is wrong" rather than "whose box is this".

**Evidence** — both sort keys fall out of the standard orderings, which is why they are spelled the
way they are: `Option<String>` puts `None` first, so local sorts above remote for free, and
`Reverse(Option<Epoch>)` puts the newest first and `None` last. Two defects were then found by
RENDERING it against that fleet, neither by a test. The row's `@host` chip had become pure
repetition — 27 columns on each of ten rows under a header that already said it — and it had evicted
the engine and the cadence; dropping it brought both back (`needs you [A] · claude  2h`). And the
header's own needy count was being shed: the full host plus `(10)` is 33 columns of a 42-column
header, so `· 1 need you` did not fit, silently removing the one thing that replaced the `NEEDS YOU`
section. The tail is now sized first. A third came from the same loop: the preview head, handed the
pane's full width, let the chip's top rung win and then clipped it to
`@me@dev-dsk-me-1a-0b1c2d3e.us-wes`; every caller now passes its own budget.

**And a review found a claim I had made worse.** `AGENTS.md` said "an attention row and the
selection are never scrolled out of sight" and I had strengthened `docs/SPEC.md` to a MUST — while
citing that guard as the reason a needy-first sort key was unnecessary. The guard has never existed:
`ls.select` is the list's only scroll control and ratatui scrolls to the selection alone. The old
urgency sections put a needy row at the top of the LIST, which is not the screen. Measured after the
review: eight sessions in the 15-row stacked tier with the selection on the last row scrolls the
needy row AND its header off the top, needy-first sorting notwithstanding — a short viewport cannot
hold two rows far apart. So the key went in anyway (a stale needy row otherwise sorted LAST), SPEC
now says what the code does, and AGENTS.md carries the negative result so it is not re-added.

The same review found `group_header` failing at the very thing it was written for: the
`THIS MACHINE (n)` arm was a fixed literal that ignored the width, so at `MIN_W` ratatui clipped the
needy count off the one section every user has; and the host arm went through `host_chip`, which
returns empty below its floor, so a narrow remote section read `" (3)"` and named nothing. Both arms
now honour the budget and the host uses `truncate_left`, which has no floor. Verified by render at
28, 34 and 44 columns against a real host — the count survives all three. Four tests it flagged as
vacuous were repaired, each checked by reverting the production change: the click-map guard was
matching the four retired section names so its body never ran, and the sort-vs-screen anti-drift
guard ran `arrange_lineage` over its own expectation, so reversing the section order left it passing.

**The real-tmux suite caught two more, and I had called this green before running it.** `ui_gallery`
drives the dashboard by POSITION, and two of its waits depended on the list's order: the `Restart`
chip is drawn only on the SELECTED card, so the click-chain ran on whichever session the new sort
drew first and `Answer · Release Gate` never appeared; and the Pending lane's card order moved, so
`k` clamped to a card the test did not name. Both expectations are order-proof now. Measured both
ways: clean `main` is 60 passed / 13 failed on this laptop (six `send_keys::codex_*`, two
`conversation_fork`, plus `autopilot_dial`, `needy_notify`, `nonblocking_checkpoint`, `driver` and
`settings_update` — CI's `real-tmux` is green on main, so they are this machine's environment), and
the branch is now 60 / 13 with an IDENTICAL failure set. Nothing in this change is attributable.

**Follow-ups** — `row_depth`'s "an ancestor outside the group does not count" arm is now only
reachable from registry data a spawn cannot produce; it is kept, and tested, because the registry can
still express it. Recorded not fixed: `last_activity` re-ranks a row on every poll, so `j` then
`Enter` can land on a row the eye did not pick — the cursor itself is safe (`refresh` keeps the id).
Not run locally: `tests/coverage_test.sh` — this machine has no `rustup`, so no
`llvm-tools-preview`; CI's `tests` job is the gate.

---
<!-- SECTION:FINAL_SUMMARY:END -->
