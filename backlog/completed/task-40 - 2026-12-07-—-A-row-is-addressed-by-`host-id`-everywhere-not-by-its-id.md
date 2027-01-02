---
id: TASK-40
title: 2026-12-07 — A row is addressed by `(host, id)` everywhere, not by its id
status: Done
assignee: []
created_date: '2027-01-02T11:01:38Z'
labels:
  - journal
dependencies: []
ordinal: 40000
workflow_history:
  - at: '2027-01-02T11:01:39Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — new `RowKey` alias in `src/bin/pmtui/app/mod.rs`, and it is now the only way to
name a row. `delegate_for_id` takes it, `UiMode::Confirming` and `ConfirmTarget::Remote` carry the
host through to the action, `remove_project`/`restart_agent` take it, `select_project_index` compares
it, `confirm_row_is_driven` resolves the restart dialog by it and the overlay reads its host from the
mode, `message_drafts` and `needy_notified` are keyed by it, the composer band reads its host from
`SendTarget`, `board_hits` carries it
so a card click selects the machine it names, `choose_switch_result` commits by it, `begin_switcher`
stops labelling a remote row with a local namesake's directory, `begin_task_create` prefills only
from a LOCAL selection, and `PreviewCapture` keys on it.

**Why** — an id is unique within one registry and a remote row brings its own, so every
`position(|v| v.id == id)` took the first match. `row_order` leads with the host and `None` sorts
first, so that match is ALWAYS the local row — deterministic, not intermittent. Live here:
`personal-wiki` exists on this machine and on the devbox.

**The worst of it was destructive, and the first draft of this change missed it.**
`delegate_for_id` answered "not remote" for a remote row with a namesake, silently, and every
delegated verb ran its local path — `d` purged the LOCAL namesake's state and dropped it from the
registry while the remote session went untouched. The confirmation that should have named the host
was blanked by the same defect, so it read like a local delete. A review found it; I had already
written "none of this family left that I know of" into this journal, which was wrong.

**Evidence** — `cargo test --all-targets -- --test-threads=1` green, fmt and clippy clean,
`tests/repo_contract_test.sh` ok. ELEVEN tests in `remote_gates.rs` plus one in `switcher.rs` pin
the family, and EVERY assertion was checked by
reverting its own production change. THREE were vacuous in the first draft and only the revert
exposed them: the switcher's root (under `app_with`'s `/nonexistent` registry every root is empty,
so it passed reverted), the create form's dir (it defaults to the cwd, so "is empty" was the wrong
expectation), and the capture cache (a hand-written `depth: 0` never matches a geometry-derived key,
so the entry was never a candidate). Roughly thirty test call sites across a dozen files had to be
adapted to the widened types — recorded so it is not mistaken for churn.

`cargo audit` exits 0 (two allowed warnings). An earlier draft of this entry said it was NOT
INSTALLED here; it is — `cargo-audit 0.23.0` arrived with the `cargo-llvm-cov` install and I never
re-checked, so a required step was recorded as skipped on a false premise.

THE IGNORED REAL-TMUX SUITE WAS RUN, and it is RED ON THIS MACHINE: 59 passed, 14 failed. Every
one of the 14 fails IDENTICALLY on clean `main`, checked by stashing and re-running each module —
`send_keys` codex 5/6, `settings_update` 3/1, `conversation_fork` 1/2, and `needy_notify`,
`driver`, `job_scheduler`'s multi-choice and `nonblocking_checkpoint` at 0/1 each. The causes are
environmental: a fixture shell script that will not exec out of the temp dir, `File name too long`
(macOS, code 63) on the deep-working-directory case, and the cases that need a real agent to report
back. Two of the 14 sit in code this change touches (the fork path and `needy_notified`), so they
were attributed individually rather than by cluster.

I first reported this suite GREEN off an exit code that was my own `grep | tail` pipeline rather
than cargo's — and the same pipeline truncated the log so the failures were invisible. Capture a
long suite UNFILTERED to a file and filter when reading.

NOT RUN: `tests/coverage_test.sh` (not meaningful on this machine — see the entry below) and
`tests/install_sh_test.sh`. CI owns those two.

**What I did NOT change** — `agent_pane_fit`, which the review listed. `fit_agent_pane` is only
reachable inside the `loop_entry` arm gated in the previous change, so its key can only hold local
ids. Verified by reading its one caller rather than taking the list as given.

**A THIRD REVIEW FOUND THE SAME CLASS AGAIN, in `R` and `c`.** `UiMode::Renaming` and
`UiMode::EditingCadence` carried no host, so their submits re-read `selected_view()` to decide
whether to delegate — and `refresh` runs on every idle tick while a prompt is open, clamping the
selection onto a neighbour when the far row leaves the listing. The local namesake sorts
immediately before the remote one, so `R` renamed THIS machine's session under the remote id
(reproduced: `renamed alpha to ZZDRIFTED`) and `c` wrote a `control.json` into the namesake's state
directory. Both modes now carry `host`, and the submit delegates on what the PROMPT captured.
`a_prompt_opened_on_a_remote_row_never_writes_this_machine_when_the_selection_drifts` loops over
both verbs and fails on a revert of either gate.

With those two modes carrying a host, `host_of`'s only callers left were `g` and `i` — which refuse
a remote row — so it could only ever return `None`. DELETED; both call sites pass `None` and say
why. The `/` switcher's result row now carries the host chip too, reserved out of the row before
the root, since two machines' rows of one name were otherwise two identical lines.

**A FOURTH REVIEW FOUND THREE MORE, and one was created by the second fix.** (1) Making
`delegate_for_id` answer `true` for a vanished remote row made `remove_project` run its delegated
branch, which DISCARDS the row's unsent composer draft — so a far row that left one poll deleted
prose the human typed, under a status saying nothing happened. Fixed by `Delegation`, a three-way
outcome: collapsing `Local` with `Refused` caused the original bug and collapsing `Sent` with
`Refused` caused this one. (2) `pending_attach_loop` carried only the pane name and the drain a
frame later re-derived the state dir from the live selection, so a `j` made the attach take the
LOCAL namesake's `input.lock` and mark its attach intent while handing the terminal to the queued
pane — leaving the pane the human was typing in unlocked for pmd. Pre-existing; the field is
`(id, session)` now, and the existing test that codified the old behaviour IN ITS NAME is
rewritten. (3) The Board keybar kept `v Audit` on a remote row after the Normal one moved to
`LocalAutopilot`. Each of the three now has a test, and each test was checked by reverting its own
production line.

Also from that review: `submit_answer` delegates on the pair it captured rather than reading the
selection a fourth time, and `create.rs`/`forking.rs` now say `view.host.is_none() && view.id ==
id` rather than resting on local rows sorting first — the reviewer showed their comments defended
the wrong property. AGENTS.md's "NOTHING resolves a row by id any more" was a FALSE ABSOLUTE and is
replaced with the rule plus the surviving sites, since a false absolute is how the next reviewer
stops sweeping.

**A FIFTH REVIEW, scoped to those six fixes, found the enum half-done.** `delegate_for_id` built
its status from the far `detail` and returned `Sent` without ever reading the EXIT CODE — so exit 3
("the far lease was contended; nothing was written"), exit 1, an older pmtui's 2 and ssh's 255 all
read as "removed" and the draft went anyway. `Sent` is gated on `Some(0)` now, matching
`deliver_remote` five lines away, which had always checked. Also fixed: `pending_fork` carries its
row key (same no-key shape as the attach), `Binding::applies`'s doc claimed it was ignored for
`Scope::Board` when the Board `v` fix depends on it being read there, and three comments still
called the enum a bool.

**Where the review was wrong, and checking beat accepting.** It described the fork drifting from a
queued REMOTE row onto the local namesake. `request_fork` delegates a remote row immediately and
never queues it, so `pending_fork` only ever holds a local row — the reachable path is the mirror,
and the fork went to the FAR host under a gesture aimed at this machine. Confirmed by revert. The
test pins the reachable direction and records why the other is not.

**Known and NOT fixed** — `src/job_engine/marker.rs` mints `stop-{project_id}-{i}-{gen}-{now}`
with no uuid while `stops.rs` includes one. Two namesakes blocking in the same second at the same
generation and index mint the same stop id, which is the last thing standing between
`submit_answer` and a wrong-machine answer. Narrower than I first wrote it: the id also carries
`{now}`, so it needs the same epoch second too. The format is persisted and matched in the ledger,
so it needs its own change. `UiMode::Answering` still carries no `(host, id)` — the common outcome
of a drift there is the dead end "that question is already answered" with the typed answer
discarded, which is a loss but not a wrong-machine write.

**Follow-ups** — `app/board.rs`, `render/decisions.rs` and `render/turns.rs` still match by
id alone. `RemoteFleet::add` still spawns a poll thread in two settings tests. A remote row shows no project directory in the switcher (`ProjectView` has no
`root`; the fleet listing does), so the chip is what tells two namesakes apart there. Three
successive drafts of this change each claimed the family was closed and each was wrong, so I am
claiming nothing about the fourth.
<!-- SECTION:FINAL_SUMMARY:END -->
