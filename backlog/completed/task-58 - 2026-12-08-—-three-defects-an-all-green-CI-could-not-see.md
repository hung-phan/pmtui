---
id: TASK-58
title: 2026-12-08 — three defects an all-green CI could not see
status: Done
assignee: []
created_date: '2027-01-02T11:01:56Z'
labels:
  - journal
dependencies: []
ordinal: 58000
workflow_history:
  - at: '2027-01-02T11:01:57Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/message_cli.rs`: a blank capture no longer reports work.
`src/remote/fleet.rs`: a far side that REFUSES the channel is not asked again until the invitation
closes, and a channel thread owns its child by pid. Four tests, and two test docs corrected where
they claimed more than they pinned.

**Why** — all five CI checks passed on `2004bec`, and an independent adversarial review of the
whole PR diff then found a false green, a 1800-ssh-exec retry loop and a child-handle race. The
false green is the one that matters: `capture_tail_styled` maps a nonzero tmux exit to `Ok("")` and
`classify_with` answers `Busy` for an empty capture — each correct alone, together a vanished pane
reported as a working agent, with its real `needs you` posture overwritten. That is the SAME bug
the human reported in v0.3.7, in the opposite direction. The reasoning for each is in
`docs/decisions.md`.

**Evidence** — each fix was checked by REVERTING it and watching its own test fail:
`a_listing_does_not_read_a_blank_pane_as_work`,
`starting_a_channel_keeps_the_guard_for_a_host_that_refused` and
`a_second_channel_refuses_to_overwrite_the_slot` each go red on the revert and green on restore.
Then `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, the full `cargo
test`, and the coverage gate on the devbox oracle. NOT run: the latch and the handle race are only
reachable with real remote hosts, so a green local suite says nothing about them — the exit-code
discriminator is exercised with shell stubs that exit 2, 127 and 255, not with an un-upgraded
pmtui.

**Follow-ups** — open and unfixed, from the same review: `classify_pane_styled` answers `Busy` for
a dialog and for a human's unsent draft, so both report `working: true` and both have their `needs
you` posture overwritten — the draft case is the common one. `consume_serve_lines` has no
frame-count bound, so past `OUTBOX_COLLECT_MAX` it keeps reading and parsing refused frames. And
the two-pass listing now costs +400 ms on the synchronous cross-host `message --to peer@host` path,
not only on the poll.

---
<!-- SECTION:FINAL_SUMMARY:END -->
