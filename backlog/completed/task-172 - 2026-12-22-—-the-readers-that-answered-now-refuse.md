---
id: TASK-172
title: 2026-12-22 — the readers that answered now refuse
status: Done
assignee: []
created_date: '2027-01-02T11:03:51Z'
labels:
  - journal
dependencies: []
ordinal: 172000
workflow_history:
  - at: '2027-01-02T11:03:52Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `ReceiptRead` and `read_receipt_disposition` in `src/spawn/files.rs`, with
`hold_reason()` as the single place that says which dispositions stop a caller. Holds at the three
launch sites (`spawning.rs` discovery, `spawn_phases.rs::settle_without_row`, and the acting frame
of `step_spawns`). Refusals with a new `ErrorCode::ReceiptUnreadable` at the dispatch replay,
`--cancel` and `--wait` in `spawn_cli.rs`, an `Err` hold in
`session_ops::write_cancel_receipt`, and the same in `spawn_harvest::job_terminal_answer`, which
guards the completion path that retires a row. `spawn --status` gained `StatusState::Unreadable` and now
lists the entry it used to drop. `skills/pmtui-spawn/SKILL.md` gained the `unreadable` bullet and a
catch-all for any state a newer pmtui names.

**Why** — a receipt crosses versions and nine readers collapsed "cannot parse" into "nothing
recorded". Two of them launch, so an unknown value became a second child doing work the first
already did. A truncated file reaches it today without any new wire format.

**Evidence** — the full gate green: `cargo build --locked`, `fmt --check`, `clippy --all-targets -D
warnings`, 3166 tests, `cargo audit`, `install_sh_test.sh`, `repo_contract_test.sh`, and the ignored
real-tmux suite at 77 passed / 0 failed on a quiet machine. FIFTEEN mutations across the four
commits, each killed by exactly one named test: dropping the acting frame's re-read; making `Illegal`
hold; never reporting a hold reason; restoring the listing's old invisibility; asserting a `kind`;
reading `unreadable` as `running`; dropping the raw state from the summary; removing either clamp
(two); each of the four new refusals; collapsing `job_terminal_answer`'s error again; taking the
unreadable entry's time from the target rather than the link; and checking a state by re-quoting it.
One mutation in the first commit survived and the answer was DELETION — `reads_as_absent` had no
caller. TWO ARMS ARE KNOWINGLY UNPINNED, both because they are unreachable from the only entry point
tests drive: `settle_without_row`'s hold, and the `note_once` key split, whose three sites cannot
co-occur for one request id. Both have `docs/review-backlog.md` rows. A third review measured the
mutation battery independently and found the earlier count short by two.

**An earlier ignored run on this same tree reported 75/2**, failing
`autopilot_dial::m_starts_autopilot_even_when_a_chat_holds_the_conversation` ("the m flip never
reported Autopilot") and `pdeathsig::the_attach_client_dies_with_the_pmtui_that_spawned_it` ("the
parent never attached a client"). Two review agents were competing for the machine during it. The
clean 77/0 run is the SAME tree, so the change is not implicated; load is NOT claimed as the cause,
because `docs/review-backlog.md` records 80 runs that tested and rejected load for a sibling
`autopilot_dial` failure on Linux. Recorded as unattributed.

**Three findings of my own, two of them from tests that already existed.** `pmtui-codex`'s
discovery-to-launch case failed my first implementation exactly as it predicted. An EACCES on the
requests DIRECTORY was being reported as `receipt_unreadable` when the honest code is
`request_unwritable`, caught by `a_request_the_dashboard_could_never_read_or_write_is_refused_by_the_command`.
And returning `Ok(())` for a hold in `write_cancel_receipt` made the harvest clear the cancel marker
with no answer written, caught by `a_cancel_on_a_stranger_keeps_its_intent_when_the_answer_cannot_be_written`.
That first test's fixture is a regular FILE where the requests directory belongs, so it exercises
ENOTDIR rather than EACCES; both reach the same arm, and the test names the behaviour correctly but
not the fault.
I also reversed a stated premise with evidence rather than reasoning: "the dashboard replaces it" no
longer holds for a torn receipt, because the writer is atomic and the broker now holds.

**THEN TWO INDEPENDENT REVIEWS FOUND SIX MORE, AND ONE OF THEM DESTROYS DATA.** Both reviewers
reached `job_terminal_answer` (`spawn_harvest.rs`) separately: the guard that exists to stop a later
pass replacing a recorded answer collapsed the error itself, so a finished job wrote a fresh receipt
OVER an unreadable one and then retired the row — worktree, log and result. The design spec
tabulated nine call sites and this was a tenth, in the file that does the deleting. Also: the
classifier tested `unclaimed` before the request-id check while its reader tests them the other way
round, so a receipt that was both foreign and `unclaimed` read as absence and got overwritten; the
dogfood message fix asserted `its state "failed" is not one this build knows` for any future NESTED
value, about states this build knows; `settle_without_row` answered `SpawnPhase::Done` on a hold,
which dropped the request for the life of the process; all three hold sites shared one insert-only
`note_once` key, so the first silenced the other two; and `--status`'s `Path::exists` dedup follows
a symlink, so one dangling receipt link listed a request twice — the second entry being the
`unclaimed` claim an earlier review had already measured as harmful.

**A THIRD REVIEW OF THE FIXES THEMSELVES FOUND THAT ONE OF THEM DID NOTHING.**
`settle_without_row`'s hold returned `job.phase`, and `step_spawns` does
`std::mem::replace(&mut job.phase, SpawnPhase::Done)` before calling `advance` — so the field is
already `Done` in there and the fix returned the very value it was written to avoid. Proved two
ways: an assertion that `job.phase == Done` at the top of `advance` passed 257 tests, and mutating
the line back to a literal `Done` broke nothing. The phase is now passed in. The review also found
that the `--status` entry took its time from a dangling link's missing TARGET (sorting it to the
front of a listing documented as newest-last), that checking a state by re-quoting the DECODED
string let serde decode it twice so `"do\u006ee"` passed for `done`, that a held row stayed enabled
and so read on screen as a running one for ever, that five of seven new classifier tests are
regression pins rather than fix pins and one of them claimed another test's credit, and that the
"two sites left collapsed" count missed `answer_orphan_receipts` — in the file whose lesson this
change had just written down.

**AND THE STATUS LINE THE HOLD WRITES DID NOT FIT 80 COLUMNS.** Laid out at the gallery's
constrained width, `{name} · finished, and its files are kept because its parent's receipt cannot be
read — {reason}` was cut at "cannot be re", losing the only words that said what was wrong — the same
class of loss `docs/decisions.md`'s "the kept row, seen in a real dashboard" already measured once.
Reworded to `finished, its files kept until its receipt can be read`, which is 60 characters before
the row's name, reads as CONDITIONAL rather than final, and matches `kept-unattested`'s wording in
the same position.

**The docs reviewer found eight false claims in my own entries**, all corrected here and in
`docs/decisions.md`: "nine call sites" (eleven), "every reader now reads the disposition" (two are
deliberately left collapsed because neither can act), `registry_unreadable` called CLI-only (the
broker writes it into a receipt), a mutation count below its own list, an unqualified SPEC MUST that
contradicted the shipped `unclaimed` carve-out, an INTERFACES promise that `summary` always carries
the raw state spelling (only when the file parsed as JSON with a `state` string), the wrong fault
named above, and `docs/DESIGN.md` left unupdated for a changed `d` rule. It also caught that my new
SKILL.md catch-all made the skill WORSE: "any other state: stop and tell the human a newer pmtui
wrote it" captured `ready`, `claimed`, `staged` and `launching`, which this build emits for a
perfectly healthy child. Those now have their own bullets, and two pre-existing errors in the same
paragraph went with them — `--status` never emits `in_progress`, and an unclaimed request IS listed.

**Dogfooded** — the real `pmtui spawn` binary against a scratch session with a receipt naming
`paused_for_review`: `--status`, the replay and `--cancel` all behave, and the receipt's md5 was
unchanged afterwards. It found a message problem no test would have: serde's variant list crowded
out the one actionable fact, so `Unsupported`'s detail now names the state and drops the list, and
the unread `raw_state` field went with it. The 380-character line was measured against `dc0d400`,
which had no clamp; no current build can emit it, because a detail now caps at 240.

**Not run yet** — `coverage_test.sh` on this branch. No dashboard dogfooding of the harvest hold:
the three fixes to it are covered by unit tests against real fixtures, not by a live terminal.

**Follow-ups** — the three new `docs/review-backlog.md` rows: a hold spends the host-wide child
budget with no release, `--cancel` still says "never asked for" on an unreadable requests directory
(pre-existing), and `settle_without_row`'s hold arm is unreachable from the only entry point tests
drive.

**Follow-ups** — a future nested `error.code` and `next_action`, and restoring to a valid `Ready` or
`Done` to prove processing resumes. The WRITER rollout boundary stays open: an old installed binary
still re-dispatches.
<!-- SECTION:FINAL_SUMMARY:END -->
