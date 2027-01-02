---
id: TASK-146
title: 2026-12-19 — codex's own title turn is not a turn of the session
status: Done
assignee: []
created_date: '2027-01-02T11:03:24Z'
labels:
  - journal
dependencies: []
ordinal: 146000
workflow_history:
  - at: '2027-01-02T11:03:25Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `codex_turn_hook_shell` (`src/worker/launch.rs`) now opens with a `case` guard on
`$0`: a payload carrying codex's title prompt exits 0 before the turn byte and before the id grep.
The pattern is anchored to the start of the first input message AND required to reach codex's own
newline-delimited `\n\nUser prompt:\n`, tested against the EXTRACTED first input message rather than
the payload, under both key spellings (`first_input_message_expr`, `title_turn_patterns`).
`src/worker/tests/codex_identity.rs` fires codex's CAPTURED title payload and asserts both halves are
skipped, a captured real turn to prove the guard did not disarm the hook, an agent payload that
merely names the prompt, and a person ASKING for a title. `docs/DESIGN.md` §6 records the exception. The real-codex gate
(`tests/integration/codex_identity.rs`) waits for codex's composer and for its own typed text
instead of sleeping 12 seconds, and fails naming any dialog rather than answering it.

**Why** — codex titles a conversation on a SEPARATE thread which fires `agent-turn-complete` like
any other. It wrote a foreign `thread-id` over the session's identity, and added a second turn byte
for one human turn. pmd reconciles the hook's id every tick, so a restart inside that window resumes
a conversation with no rollout file.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo audit`, `tests/install_sh_test.sh` and
`tests/repo_contract_test.sh` all clean. 12 `codex_identity` unit tests pass, and they execute the
REAL notify argv, so they are behavioural rather than string checks. Two of them fire payloads
captured VERBATIM off a live codex 0.179 — a real turn and the title turn itself — which is what
shows the pattern lines up with codex's bytes rather than with a belief about them. Both guards are
mutation-verified: deleting the `case` arm reddens the title-thread test, and widening the pattern
back to an unanchored match reddens the new naming test.

An independent review agent found the first version of this guard matched the sentence ANYWHERE in
the payload, and demonstrated it by running the generated shell: an `agent-turn-complete` whose
`last-assistant-message` merely NAMED the prompt wrote neither the id nor the turn byte. The same
review found the real-codex gate broke on the FIRST id and asserted `turns >= 1`, so it passed on the
unguarded code too. Both are fixed here — the anchor, and `turns == Some(1)`.

`cargo test` is NOT reliably green on this devbox, and was not before this change either:
`remote::tests::fleet` fails `Text file busy (os error 26)` on a RANDOM member, 3 tests in one run,
1 in another, 0 in a third. Diagnosed today as ETXTBSY on the fixtures' own fake `ssh` stub — a
sibling thread's `fork` inherits the still-open write fd — and filed in `docs/review-backlog.md`
rather than fixed here, to keep this diff to one subject. The first version of that row prescribed
write-then-`rename`; that is WRONG and the row now says so, because `rename` keeps the inode the
inherited fd refers to.

THE MANDATORY REAL-CODEX GATE PASSES, after the operator answered codex's hook-review dialog:
`real codex turn captured conversation id 01a28f29-5666-7721-8386-ccc734703396`, in 5.70s.

It first failed, and was already failing on `main` before this change: both runs reported
`turns: None`, no id, and 192.89s against an EMPTY composer. Cause measured today: codex 0.179 draws
its composer and THEN a "Hooks need review" dialog, so the old blind send-keys went to the dialog
and the blind `Enter` answered it. With the new wait the gate reported the real blocker in 10.85s
instead of a phantom missing-id bug in 193s. pmtui itself already classifies that dialog
(`CODEX_HOOKS_REVIEW`, `src/tmux/dialog.rs:418`), so no product gap was found behind it.

A GREEN GATE IS NOT PROOF, and two rounds of peer review (the `pmtui-codex` session, asked through
`pmtui message`) were needed before this file said so honestly. The first mutation run — guard's
`case` body replaced by `:` — reported `turns: Some(2)` and was written up as live proof. RERUN, THE
SAME MUTATION PASSED: the title's notify can arrive after the gate reads the byte count. The gate now
waits up to `SETTLE` (45s) for a second byte and fails the moment one appears; measured both ways,
guarded it passes in 50.72s and with the guard disabled it fails in 6.21s. THAT IS STILL A BOUNDED
CHECK: the reviewer then delayed a disabled guard's title arm by 60s with a marker, the marker
appeared — so the title really fired — and the gate passed in 50.67s regardless. No wait proves the
absence of an asynchronous event. The deterministic proof is the unit test firing codex's CAPTURED
title bytes; the live gate proves the wire contract; `turns == Some(1)` is the net around both, and
is labelled as a net at the assertion.

THE TITLE PAYLOAD IS NOW CAPTURED, which is the durable proof instead. Logging `$0` ahead of the
guard during the gate's own launch produced codex 0.179's real title payload, and it moved the design
twice. Its instructions end `\n\nUser prompt:\n`, so the pattern now requires BOTH ends of the
template rather than only the opening — closing the last false positive, a first prompt that merely
OPENS with codex's sentence, which is the kind of thing a session working on this feature would send.
And the title landed SECOND, so the foreign id overwrote a good one and STAYED; the earlier note that
it lands near the start of the first turn described one ordering of a race. Those bytes are now
`CAPTURED_TITLE_PAYLOAD`, and the title test fires codex's own payload instead of a hand-written one.

Two more from the same review: every `Enter` in the gate now rechecks the pane through the product's
own `classify_dialog` before pressing, because a dialog can open between the draft check and the
keystroke; and teardown became a `Drop` guard, since an `assert!` firing on a blocked startup left a
live codex and a scratch tmux server running.

A hand-rolled `codex -c notify=…` probe was ALSO tried, to capture the title payload verbatim, and
was abandoned on purpose: a bare launch asks "Trust this folder?", and answering that is the one
thing `docs/DESIGN.md` §5 forbids. The tmux server was killed without answering it.

**Follow-ups** — unmeasured by anyone: whether `/new`, resume or fork fires the title thread again,
and what the previously missing turn ends cost `turn_signal_health` and the `WorkerStuck` count.
Also open: the `remote::tests::fleet` ETXTBSY flake above, which has no clean fix yet.
<!-- SECTION:FINAL_SUMMARY:END -->
