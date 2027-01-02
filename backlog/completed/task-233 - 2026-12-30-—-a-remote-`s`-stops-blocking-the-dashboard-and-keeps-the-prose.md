---
id: TASK-233
title: 2026-12-30 — a remote `s` stops blocking the dashboard, and keeps the prose
status: Done
assignee: []
created_date: '2027-01-02T11:04:53Z'
labels:
  - journal
dependencies: []
ordinal: 233000
workflow_history:
  - at: '2027-01-02T11:04:54Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `deliver_remote` dispatches `session --message` through `spawn_write` and answers
`Delivered::Dispatched`; `drain_sent_messages` collects the far host's words on every frame.
`Delivered` replaced the `Option<String>` whose `None` meant LOCAL. `submit_send`'s five success
effects are one `finish_send` the drain shares. A second send to a session already in flight is
refused.

**Why** — the same render-thread freeze #260 fixed for the Scheduler, on the surface where a human is
mid-sentence. The composer could not simply close on dispatch: `s` carries prose.

**Reviewed by `pmtui-codex`, which broke four of these by running them** — the row-and-bytes
identification of a submission (fixed with a tag), `Err` after `spawn` reported as a failed send
(fixed with `fleet::Unreached`), a host-only failure sentence that two rows share (fixed by naming the
row), and quitting with a send out saying nothing (fixed with a warning after the restore). Its two
remaining asks are declined with reasons in the decision entry.

**Evidence** — seven mutations, each killed by exactly its own test: the in-flight refusal and the
answer's text comparison (`a_second_send_is_refused_and_the_first_answer_spends_only_its_own_text`),
the ssh-loss arm (`a_dropped_link_leaves_the_send_unknown_rather_than_failed`), a dispatch that spends
the send at once (`a_message_typed_here_is_delivered_over_there`), the drain's wiring both removed and
moved below the `handled_key` gate (`a_dispatched_sends_answer_is_collected_by_the_frame_itself`), and
the submission tag reverted to the row-and-bytes comparison
(`a_second_send_is_refused_and_an_answer_closes_only_its_own_composer`).
That last test exists because reverting a mutation with `git checkout` silently DELETED the wiring
line — the line was unstaged — and nothing else in the suite noticed, since every other test calls
the drain itself.

**Follow-ups** — the remaining inline call sites in `remote_ops.rs`: session create (no id to key on
yet), `--fork`, `--restart`, and the two compatibility continuations; plus the inline remote audit and
steering reads. Untested: the drain when a row is REMOVED while its send is out — reasoned safe (the
answer only reports, and nothing recreates the row) but not exercised.
<!-- SECTION:FINAL_SUMMARY:END -->
