---
id: decision-292
title: 2026-12-30 — a remote send is dispatched, and only its own answer spends it
date: '2027-01-02T10:59:39Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `s` on a remote row hands `session --message` to `spawn_write` and returns
`Delivered::Dispatched`. The composer stays open holding the prose, the draft stays, and nothing is
acked until that send's own answer arrives through `drain_sent_messages`, which runs on EVERY frame
including one that handled a key. The in-flight registry is keyed by `SendKey { ssh, registry, id }`
— the ssh TARGET, not the label a row shows. A second send to a key already in flight is REFUSED.

**Evidence:** the same 40.2s render-thread freeze measured for the Scheduler in "a delegated write
runs off the render thread, under a key" (2026-12-30) is reachable from `s`, which is worse placed:
the human is mid-sentence. `s` also carries something no other delegated verb does — prose a person
typed — so the composer could not simply be closed on dispatch.

**Alternative rejected:** queueing a second send FIFO. Two sends to one session are both wanted and
in order, so FIFO looks right. `pmtui-codex` named why it is not: if the first FAILS, delivering the
second is a choice this side cannot make for a human who has not seen that failure, and even after a
success the conversation, the pane or the intent may have moved. `session --message` is also not
idempotent — it TYPES A TURN into a live agent, so a duplicate is two turns, not one.

**Alternative rejected, then MEASURED WRONG AND REPLACED:** identifying the send by its row and its
bytes. `pmtui-codex` broke it by running it: dispatch "yes", `Esc`, reopen the same row, retype an
identical "yes" — the first answer closed the SECOND composer and applied the FIRST submission's
return route, sending the person to the board. Two hosts sharing a label while answering different
registries are likewise two legitimate sends under one `RowKey`, and that closed the new form too. So
the send carries a SUBMISSION TAG: `SendSlot::tag`, minted in `deliver_remote`, recorded by
`submit_send`, and CLEARED by `begin_send`. The captured return route went with it — when the tag
matches, the live composer's own route is by definition the right one.
`a_second_send_is_refused_and_an_answer_closes_only_its_own_composer` drives the break through the real
key path, and `an_answer_from_another_registry_does_not_close_this_composer` drives the second.

**Only a command that never STARTED sent nothing.** `run_delegated`'s `Err` was read as "could not
reach", but `fleet::run_keyed` answers `Err` for an oversize read, an IO error and a failed `wait` —
all with the far command ALREADY RUNNING. `pmtui-codex` built a stub that performed its side effect
and then answered 4 MiB + 1: the side effect was there and the dashboard said the send had failed.
`fleet::Unreached { why, after_spawn }` now separates them, and `run_delegated_write` is the write's
entry point; `run_delegated` and `run_bounded` map to `.why`, so no other caller changed. The match
order moved with it: exit 0, then `ssh_itself_failed` AHEAD of the far side's own words — 255 means
the exit code is not the far command's, so a document that parsed cannot be trusted to be the whole
answer — then the refusal arms.

**Every failure names the ROW, not only the host.** Two sessions losing the same link produced the
same host-only sentence, and `record_status` drops a repeat of the newest line, so one of the two
answers vanished from the log as well as the screen. Reported by `pmtui-codex`. The same class, found
here: `record_status` runs ONCE per frame, after the whole drain, so two answers in one frame recorded
only the last — both drains now record per answer.

**Quitting cancels nothing, so it says so.** `App::outstanding_sends_warning` names each destination
and the unknown fate, printed after the terminal is restored. Silence reads as "cancelled", which is
how a person sends their prose a second time.

**Both halves of the composer test are necessary, and each was measured.** The tag alone still lost
work: the composer STAYS OPEN after a dispatch, which is the point, so a person keeps typing into it —
`pmtui-codex` submitted "yes", added words to that same composer, and the first answer closed the form
and discarded words that had never been sent. So the live composer must match the tag AND still hold
the submitted text. The text alone was the earlier break. `words_added_after_a_dispatch_are_not_discarded_by_its_answer`
pins the first; `a_second_send_is_refused_and_an_answer_closes_only_its_own_composer` the second.

**Quitting reports the answered as well as the pending.** `q` breaks the loop BEFORE the frame's
drain, so a send that finished since the last one has its result sitting in the slot — a refusal,
possibly. Reporting only the pending ones dropped it with no screen and no log line, which
`pmtui-codex` measured; `report_sends_at_exit` snapshots both and LOGS the finished ones, because the
status pane is already gone.

**The row is identified only when its label cannot stand alone.** Chrome names the label and not the
id — that rule is why `shown_name` exists, and three tests assert the id is absent. But a far refusal
such as "attached there — type it in that pane" names no row at all, so two rows sharing a label
worded themselves identically and `record_status` dropped the second. `App::sentence_name` adds the id
ONLY when another row shows the same label.

**A LIMIT THIS CHANGE WIDENS AND DOES NOT CLOSE:** the wire carries a row's ID, never its
destination, so a row recreated under a different root between dispatch and execution receives the
message. `pmtui-codex` measured it — absent, the send refuses; recreated, the same command reports
`Changed` against the replacement. That is the wire contract and not the dispatch, and the window is
NOT newly longer — the synchronous version spent the same ssh round trip in flight. What grows is the
set of reachable interleavings: this dashboard can now navigate away and issue a conflicting lifecycle
action while a send is out. `docs/review-backlog.md` carries the row with the fix named: pass the
expected root and refuse a mismatch far-side, as `terminate_bound` already does for a destructive
step. An older far pmtui REFUSES an unknown flag (exit 2, `usage_error`) rather than ignoring it, so
the hazard there is a deliberate fallback, not a silent one.

**The limits kept, named rather than fixed:** a draft SAVED AGAIN with byte-identical text after its
send went out is cleared by that send's answer. That is UNSENT INTENT lost, not merely keystrokes —
`pmtui-codex` refused the softer wording, and it is right that an identical draft can be a second turn
a person meant to send. Only a generation counter on every draft could tell them apart, so the limit
is named in the code and waits for drafts to gain a version for some other reason. And the in-flight
guarantee is per CONFIGURED TARGET SPELLING, not per physical pane: two ssh aliases for one host are
two keys, so a send through each is two sends. Every lock path in this product is derived the same
way, so changing that is one decision about all of them and not this change's to make.

**Consequence:** every failure wording on this path must keep a word `render::chrome::status_is_failure`
matches ("failed" or "could not"). A status it does not match is drawn GREEN, and the synchronous
version could not hit that trap because its `Err` was formatted by `submit_send`. Three assertions now
pin it. And the two ssh failures stay distinct, as "which failure it was has one definition, not six
compromises" (2026-12-30) requires: ssh that could not START sent nothing and reads as a failure; ssh
that died AFTER dispatch may have delivered, so it says the fate is unknown and points at the far pane
rather than inviting a second copy of someone's prose.

**Consequence:** `Delivered` replaced an `Option<String>` whose `None` MEANT LOCAL. A dispatched send
answering `None` would have typed a human's prose into the LOCAL pane and reported it delivered. The
type makes that unrepresentable; `replies.rs` now matches `Locally` explicitly rather than `Ok(_)`,
because its ack claims delivery.

**Confirmed means the exit code, not a far document.** `pmtui-codex` asked which. Exit 0 with no
parseable detail is still DELIVERED, as it was before this change — `a_silent_but_successful_send_is_still_reported`
pins it — because the far pmtui's exit code IS its answer and an older far build need not produce a
document for its word to count. The document only supplies the wording.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

