---
id: TASK-46
title: 2026-12-07 — a paused remote row stops showing its dead pane's transcript
status: Done
assignee: []
created_date: '2027-01-02T11:01:44Z'
labels:
  - journal
dependencies: []
ordinal: 46000
workflow_history:
  - at: '2027-01-02T11:01:45Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/render/preview/mod.rs`: in the remote arm of `render_preview`
the `gone` guard is tested BEFORE the kept capture, so a pane the far tmux no longer lists reads
"no agent running there" instead of its last transcript under a `· live` title. And
`RemoteFleet::pane_gone` now orders its two sources BY AGE rather than by kind — review showed the
arm order alone shipped a worse bug than it fixed (below). Three tests in
`src/bin/pmtui/tests/remote_gates.rs`, three in `src/remote/tests/fleet.rs`, one of them a rename.
`src/remote/fleet.rs` also carries a doc-comment move: "seed one pane's last capture" was sitting
on `seed_pane_gone_for_test`, two functions away from the one it describes.

**Why** — reported from use: pausing a remote session left its preview showing the conversation.
The arms ran `Some(text) => PreviewLog::Pane(text)` first, and the background fetch deliberately
KEEPS its last text when a capture fails — so once the pane died the stale transcript always won
and `gone` was reachable only by a row that had never captured at all.

**Evidence** — the row was real: `blackbolt` on the devbox read `enabled: false` with
`pm-blackbolt-3289e252` absent from `tmux -L pmd ls`. All three existing `gone` tests pass with
the bug present, because none seeds a capture first; the new test reproduces the frame exactly
(`alpha · live` drawing the seeded text) and fails on the unfixed code. The two production changes
were reverted SEPARATELY to attribute each test, because the project has shipped vacuous
assertions three times and a revert is the only proof that counts. Reverting the ARM ORDER alone
(`_ if gone` → `None if gone`) fails
`a_paused_remote_row_stops_showing_the_transcript_its_dead_pane_left_behind` and
`a_remote_row_absent_from_the_latest_pane_set_also_stops_showing_its_transcript`. Reverting
`pane_gone` alone to its set-first form fails
`a_capture_newer_than_the_pane_set_still_renders_the_running_agent` and
`a_later_capture_overrides_a_pane_set_that_never_saw_the_session`. The remaining two —
`a_later_pane_set_overrides_an_earlier_capture` and
`a_capture_that_reached_nothing_does_not_answer_for_the_pane` — pass under BOTH forms and are
stated here as GUARDS rather than regression tests: they pin the two directions a future change
must not break, and neither would have caught this bug.
`cargo clippy --all-targets -D warnings` clean; `cargo fmt --check` clean;
`tests/repo_contract_test.sh` ok; `cargo audit` clean (2 allowed warnings);
`tests/install_sh_test.sh` ok — the last two recorded because review noted Required Verification
names them and an earlier draft of this entry listed neither, which reads as "not run". Then verified end to end against the same real
host with a scratch registry and a private tmux socket: the title is `blackbolt · open` with
"no agent running there — press Enter to resume it", while the genuinely live `prototypes` row on
that same poll still renders its transcript — so the working case is intact. NOT RUN:
`tests/coverage_test.sh` and the ignored integration suite (both are CI's absolute numbers, and the
local LLVM/rustc profile mismatch makes a laptop coverage verdict unreliable — see the 2026-12-05
entry). The recency rule itself is pinned by test and read from the code; it was NOT reproduced
against a real host whose `--list` fails while its `capture-pane` works.

**What the SECOND review caught** — the recency rule was built on the wrong timestamp.
`PreviewSlot::at` is the retry clock and advances on a FAILED capture, and
`slot.gone = matches!(outcome, NoPane)` ran unconditionally — so one `Capture::Unreachable` erased
an established refusal, kept the old text and re-stamped the clock, and `pane_gone` read that as
"present, as of now". An ordinary ssh outage therefore redrew a dead pane's transcript for its
whole duration: the reported bug, restored. Fixed with a second clock (`answered_at`, stamped only
by `Text`/`NoPane`, with `Unreachable` changing no answer), and the fold split out as
`apply_capture` so an outage is testable without ssh. The review also showed case (2) was only
REDUCED, not fixed, because both stamps were completion times and a cold round trip runs to 8s —
both are now stamped when the command is SENT. And it found two false doc claims of mine: that all
four "silence is not death" guards protect the preview (only the exit-code test does) and that a
gone row "would never re-fetch" (only until the next poll contradicts it). It independently
verified all five of my test-attribution claims by real reverts, cleared the lock ordering
(`pane_gone` is the only both-locks reader and holds neither across the other), and proved by
experiment that the `fetched` seam change alters no pre-existing assertion.

**What the FIRST review caught** — the first cut promoted the poll's pane set to the highest authority, and
that set says "gone" about a LIVE pane in two ordinary states: it is kept across a failed poll (and
the far `pmtui` answering `--list` is a different program from the far `tmux` answering
`capture-pane`, so one breaks while the other works), and even a fresh set predates any pane
started since it was taken — so an enabled row read "no agent running there" for up to 2s right
after its host started it. Ordering the two sources by age fixes both. Review also found the first
test argued from the listing while seeding the capture, leaving the pane-set branch — the one
carrying the hazard — with no coverage; and that `AGENTS.md` asserted `HostSnapshot::panes` is
"never kept across a failure", which the code and the field's own doc contradict. Both corrected.

**Follow-ups** — a resume whose agent dies AFTER tmux establishes the session still reports
success: `claude --resume <bad id>` survives `launch_interactive`'s immediate `is_alive` because
Node start-up outlives it (`tests/integration/stubs.rs` documents the timing), so the human is
told "resumed" and left to infer the failure from a red row. Not fixed here; an honest check costs
a wait on every resume, which needs its own measurement.
<!-- SECTION:FINAL_SUMMARY:END -->
