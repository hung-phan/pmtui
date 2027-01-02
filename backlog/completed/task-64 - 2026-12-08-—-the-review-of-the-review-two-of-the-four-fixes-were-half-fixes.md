---
id: TASK-64
title: '2026-12-08 — the review of the review: two of the four fixes were half fixes'
status: Done
assignee: []
created_date: '2027-01-02T11:02:02Z'
labels:
  - journal
dependencies: []
ordinal: 64000
workflow_history:
  - at: '2027-01-02T11:02:03Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `spawn::fit_receipt` now sheds `touched` until the SERIALIZED receipt fits
`MAX_REQUEST_BYTES` (halving search, `to_vec_pretty` + newline, the encoding `write_json_atomic`
uses) instead of trusting a 256-entry count cap. `fleet::fetch_outbox` filters on
`ReplyToken::parse` alone instead of `OutboxReply::refusal`. `message_cli` and `spawn_cli` gain
`every_value_flag_is_known`, which holds `VALUE_FLAGS ⊆ KNOWN_FLAGS`, plus the "add a new argument
in the same commit that parses it" note the session surface already carried. Four now-false
comments and one SPEC sentence corrected.

**Why** — an independent review of yesterday's fixes found both of them incomplete, and the
receipt one with a measurement: 256 paths of 174 characters beside a maximal `JobResult` is 67,801
bytes against a 65,536 cap, so the infinite re-dispatch the fix exists to prevent was still
reachable. The outbox filter was too WIDE in the other direction — `refusal()` has three arms and
only the token arm is unackable, so the fix was stranding far files it could have deleted and
silencing `DROP_TOO_LONG`, the only drop reason a human sees and the only one that loses prose a
human wrote.

**Evidence** — both new legs proven red on revert, which is the only check worth reporting here:
with the byte test replaced by `if true` the receipt test fails on "a BYTE-bounded receipt is
readable however long its paths are"; with `--ack` removed from `KNOWN_FLAGS` the drift guard names
it. `cargo test --lib remote::tests::fleet` green on the narrowed filter with the collected set now
asserted as two replies rather than one. Full verification and the devbox coverage oracle below.

**Then a second reviewer found the receipt fix had reopened the same bug in a 26-byte window.**
`touched_total` is skipped when `None`, so measuring the document BEFORE adding it under-counts by
the field's own width: a receipt landing in `(cap - 26, cap]` passed `fit_receipt`'s check and was
written over the reader's limit — the infinite re-dispatch again. The assignment now happens above
the measurement. `a_receipt_near_the_cap_is_still_readable_whatever_the_count_field_weighs` pins it
and FAILS AT EXACTLY 65536 of 65536 bytes when reverted. Its first cut passed against the defect
because it swept one coarse knob (path length moves 256 entries at once) and never came within
11 KB of the cap; it now tunes a second byte-wise knob onto the boundary and FAILS if it cannot
find it. The same reviewer found `collect::plan` had no empty-text arm, which the outbox narrowing
had assumed: a whitespace-only reply was delivered as an envelope with no body. It is now dropped
silently and acked. Four comments and a decision entry that described the absent arm are corrected,
and the measurement narratives are out of both source files per `AGENTS.md`.

**Follow-ups** — the review's 19 remaining findings (risks, quality, nits) are open, as is the
remote audit surface the user approved building. Three real-tmux tests failed on the first full
`--ignored` run: `pmd_refresh::a_live_pmd_restarts_itself_onto_a_new_build` passed on a quiet
machine, `job_scheduler::supervisor_selects_a_live_multi_choice…` stopped on a live agent's own
interactive question, and `ui_gallery::laptop_ui_gallery_renders_real_main_interaction_states`
fails REPRODUCIBLY at 80x24 on `message-long` — and fails at the IDENTICAL assertion on
`origin/main` in a clean worktree, so it is pre-existing and not from this work. CI passes it, so
the cause looks machine-local (the composer is gone from the pane after a 660-character
`send-keys -l`). Not investigated further here; the other two failures came from a concurrent
`cargo test` replacing `target/debug` mid-run, which is also what `pmd_refresh` exists to detect.
<!-- SECTION:FINAL_SUMMARY:END -->
