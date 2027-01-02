---
id: TASK-154
title: 2026-12-20 — the answer overlay drew one stop and submitted another
status: Done
assignee: []
created_date: '2027-01-02T11:03:33Z'
labels:
  - journal
dependencies: []
ordinal: 154000
workflow_history:
  - at: '2027-01-02T11:03:33Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `App::answering_stop` (`src/bin/pmtui/app/refresh.rs`) is now the single lookup
behind the open overlay, read by `render/answer.rs`, by the option cursor in `keys.rs` and by
`submit_answer`; the renderer draws THAT stop rather than `stops.first()`, and both the other two
dropped their own copies of the lookup. When the captured stop is gone the overlay says "that
question is no longer open" and the keybar sheds `Submit`, because Enter there can only report that
nothing was sent. `both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn` gives both stops
real questions and options and holds the overlay OPEN across the retirement.

**Why** — a peer review drove the real dashboard and overturned the "rendering only" conclusion in
the entry below. Answer A, reopen A, let the scheduler retire A with the overlay up: the frame
changed to B and B's options over A's draft while the keys still targeted A, and Enter reported "that
question is already answered — nothing was sent" with only A in `answers.json`. The reply typed
against the displayed question was thrown away. Before retirement the same divergence let a second
submit replace A's effective reply instead, since `answers_extra` takes the last entry.

**Evidence** — mutation-verified: putting `stops.first()` back in the renderer reddens the test on
the new assertion, and the failure output is the defect itself — `stop-b (hard) · capability`,
`publish the results?`, `1 publish`, over `> a draft for A_`. Restoring the keybar's old scope list
reddens the `Submit` assertion the same way. Driven end to end at a live 150x45 dashboard: `s`, type
a draft, retire the stop on disk, read the notice, Enter writes nothing, esc then `s` answers the
sibling alone. 1651 bin tests pass; clippy clean; 77 ignored integration tests pass.

**A SECOND REVIEW CORRECTED THIS ENTRY BEFORE IT LANDED, and two of its findings were about claims
rather than code.** The first draft said the renderer, the cursor and the submit all read one lookup
while `submit_answer` still hand-rolled a byte-identical fourth copy — now it really does call the
helper, which matters because the next edit to that rule (pinning the row by `(host, id)`) has to
reach every reader. The first draft also credited the `(stop_id, answer)` pairs comparison with
pinning "a reply landing against the wrong stop"; the test never constructs that state, so the pairs
form is a tautology there and the claim is withdrawn. Only the two `screen.contains` assertions bind
the renderer, and the test's own doc comment now says so. Measured, not argued: deleting those two
and reverting the renderer leaves the test GREEN.

Also from that review and fixed here: the overlay said "that question **was answered**", which it
cannot know — a park replaces `open_stops` wholesale, autopilot going off empties it, an unreadable
ledger renders no stops, and a removed row moves the selection. "No longer open" is what is visible,
and `submit_answer`'s status now agrees. `App`'s own field comment claimed "production sets it only
through `begin_answer`", which was false (three reopen sites in `submit_answer` set it too), and that
sentence was the safety argument for the whole design.

The last of that review's findings was a latent one it could not make reachable and nor could I:
`resolve_answer`'s pane-dialog arm read `options.get(choice)` unclamped where the marker-stop arm
beside it and the renderer both clamp, so a cursor past the end refused a dialog whose chosen option
was on screen under it. Clamped, with
`a_pane_dialog_choice_past_the_end_sends_the_last_option_the_overlay_showed` asserting it directly,
because no key sequence reaches that state — a pane-dialog stop's option list never shrinks under
its own id. Filing it would have left render and submit disagreeing in the one file whose whole
point this week is that they must not.

**Not taken:** deleting `answering_stop`'s production-dead `None` arm. Measured at 18 failing tests,
all of which build `UiMode::Answering` by hand, so the branch is kept with a `shortcut:` note naming
the structural fix (move the id into `UiMode::Answering`) instead.

**Corrects the entry below, twice.** The count was never missing: the preview head prints "N
decisions" and the stops block reserves a row per sibling. Rendered on the test fixture at 150x45:
"⧗ waiting 57y · 2 decisions", then a `stops · press s to answer` block naming stop-a with its
question and option. And a row does NOT need a live terminal before open stops surface — that
fixture has no terminal and no pmd, and renders `needs you` with both stops. What I actually saw
under tmux was my own hand-written ledger fixture being wrong, and I wrote it up as a product rule.

**Follow-ups** — the backlog row is rewritten around the real defect. The `advice_queue` sequencing
and the decider-situation row are untouched.
<!-- SECTION:FINAL_SUMMARY:END -->
