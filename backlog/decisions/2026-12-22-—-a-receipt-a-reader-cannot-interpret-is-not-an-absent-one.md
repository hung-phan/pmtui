---
id: decision-217
title: 2026-12-22 — a receipt a reader cannot interpret is not an absent one
date: '2027-01-02T10:58:05Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `ReceiptRead` (`src/spawn/files.rs`) is a READ-SIDE disposition, separate from the job
lifecycle: `Missing` / `Understood` / `Illegal` / `Unsupported` / `Unreadable`. ONLY `Missing` is
absence. `hold_reason()` names the dispositions that stop a caller from acting, and `Illegal` is
deliberately NOT one of them. Every reader that collapsed `read_receipt`'s `Err` AND COULD ACT ON IT
now reads the disposition: discovery, `settle_without_row`, the acting frame of `step_spawns`,
`spawn --status`, the dispatch replay, `--cancel`, `--wait`, the dashboard's cancel receipt, and
`job_terminal_answer`.

THREE SITES ARE LEFT COLLAPSED ON PURPOSE, because none of them can act. `spawn_cli.rs`'s receipt
attached to a `request_conflict` sits behind the new hold, so the worst it does is render
`receipt: null` on a conflict; `endpoint_of` answers `Endpoint::Unknown`, which its own doc already
defines as proof of nothing and which keeps every file; and `answer_orphan_receipts` uses
`let … else { continue }`, so it skips the id and writes nothing. THE THIRD WAS MISSED BY THIS
ENTRY'S OWN FIRST VERSION, which had just finished saying that an enumeration built from a grep of
one function name is not a proof of coverage. A third review found it.

**Evidence.** `ReceiptState`, `ErrorCode` and `NextActionKind` are closed serde enums and a receipt
crosses VERSIONS — a child's dashboard writes it, a parent's CLI reads it. ELEVEN production call
sites read a value they had never heard of as nothing recorded — the nine the spec tabulates, plus
two in `spawn_harvest.rs` it never counted. Two of the eleven LAUNCH and one DELETES. No new wire
format is needed to reach it, and NO IN-PRODUCT WRITER produces one either: every receipt write goes
through `write_json_atomic`, so reaching this needs an external writer, a restore, a downgrade, or
media corruption. The spec's "a truncated file does it today" is true of the file system and not of
pmtui, and the oversized case was already closed by `fit_receipt`. That narrows the trigger; it does
not narrow the consequence, which is a deleted worktree. `pmtui-codex` specified the shape
over four rounds and wrote the acceptance list, which is in
`docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.

**Its discovery-to-launch case caught the first implementation.** I held at discovery and at the
pre-check, and the case FAILED on the first run: `step_spawns` runs discovery once behind
`if !self.spawn.recovered`, then every frame takes the queue from memory and advances each phase
directly, so a job queued before the receipt changed launched from a frame that never read the
file. The hold is now re-read on the frame that ACTS. The case's byte-identical receipt assertion
is the one I would not have written, and it earns its place: it catches a hold that correctly
refuses to launch and rewrites the file anyway.

**`unclaimed` stays absence, by the earlier measurement.** → "an unclaimed request is reported, not
omitted". A forged `unclaimed` receipt would otherwise burn a request id for ever, and the test that
existed asserts only that the PARSE fails — not what the broker then does. A disposition that held
everything unparseable would have reversed that silently. Hence `Illegal`, and hence `hold_reason`
rather than a match on the variants at each site.

**A read that could not even LOOK is not a receipt.** Measured: `read_receipt` answers `Err` both
for a file it could not use and for a DIRECTORY it could not open, so an unreadable
`spawn-requests/` was reported as `receipt_unreadable` ("retrying will not help") where the honest
answer is `request_unwritable` ("try later"). `read_receipt_disposition` now answers `Missing` when
`symlink_metadata` on the path fails — a dangling symlink still counts as something occupying the
id. Safe as `Missing` because nothing can launch through a directory that cannot be opened: the
broker cannot read the REQUEST either, and the caller's own next write fails on the same fault with
its own code. Found by `a_request_the_dashboard_could_never_read_or_write_is_refused_by_the_command`,
which already existed.

**A HOLD IS AN `Err`, NOT AN `Ok(())`.** `session_ops::write_cancel_receipt` returning `Ok(())` for
a hold made the harvest clear the cancel marker without an answer having been written — the write-
order regression `a_cancel_on_a_stranger_keeps_its_intent_when_the_answer_cannot_be_written` guards,
reintroduced from the other side. `Err` keeps the marker pending and reaches a human's `d` as a
warning, so their removal still goes through.

**A `--wait` on a receipt it cannot read is futile, which reverses a stated premise.** The comment
at that site said an unreadable receipt "counts as no receipt yet: the dashboard replaces it". That
is now false twice over: `write_receipt` goes through `write_json_atomic`, so pmtui's own writer
never leaves a torn file for anyone to wait out, and the broker HOLDS on a receipt it cannot read
rather than writing the next transition over it. So the poll re-reads the same bytes until the
deadline and reports `in_progress` — a parent left polling a child it will never hear about. The
wait now ends with the refusal.

**Exit 1, and a new `ErrorCode::ReceiptUnreadable`.** `docs/INTERFACES.md`'s 3 means "ask again", and
asking again reads the same bytes. The code is new rather than reused because every existing one
carries a different instruction: `request_conflict` says rerun with the original arguments, and
`request_unwritable` says try later, and `request_unwritable` is the precedent for a code only the
CLI produces. `registry_unreadable` is NOT one, despite reading like it: the broker writes it into a
receipt through `self.fail` (`spawn_phases.rs`).

**`--status` gains the entry, with its own state word.** `StatusState::Receipt(_) | Unreadable` lives
in `src/bin/pmtui/spawn_status.rs` and is WRITE-ONLY: nothing deserializes a listing back into a
receipt, so `unreadable` can never become a value a receipt file carries. That is the whole reason
the catch-all is not a `#[serde(other)]` variant inside `ReceiptState`. A
PRESENT RECEIPT FILE NOW YIELDS EXACTLY ONE ENTRY: the dedup filter had already taken the request
out of the unclaimed arm on the strength of that file, so `.ok().flatten()?` made the child vanish
from the one command whose whole job is to say what became of each child. `kind` is `null` on that
entry, because the receipt is the only thing that knows it.

**THE STATE NAME REPLACES SERDE'S MESSAGE, and that came from running the binary.** Dogfooded with
the real `pmtui spawn` against a scratch session and a receipt naming `paused_for_review`: serde's
"unknown variant" error enumerates every state this build knows, so one child's line was 380
characters, the clamp cut it mid-word, and the only actionable fact was the first twenty. Nothing in
that list is something an agent can act on. `Unsupported`'s detail is now
`its state "paused_for_review" is not one this build knows`, which keeps the spelling the spec asked
for — in the message rather than in a field. The `raw_state` field went with the change: once the
detail carried the word, nothing read the field, and a field nobody reads is not a diagnostic.
`Unreadable` keeps serde's message, because for malformed bytes it is the only information there is.
Both clamps stay: the state name comes out of the file and is bounded only by `read_capped`.

**THE TENTH SITE WAS THE DESTRUCTIVE ONE, AND THE SPEC NEVER COUNTED IT.** `job_terminal_answer`
(`spawn_harvest.rs`) is the guard whose own doc says the recorded answer "a later pass must not
replace" — and it collapsed the error. On an unreadable receipt it answered `None`, so
`finish_job_row` wrote a fresh receipt OVER the parent's answer and then retired the row, deleting
the worktree, the log and the result. Two independent reviewers found it in the same hour, one of
them reproducing it with a probe: receipt rewritten to `done`, row gone, worktree pruned. It now
answers `Err(reason)` and `finish_job_row` takes the same "unknown, so keep everything" arm the
unreadable session list already had. The lesson is about the SPEC, not the code: an enumeration of
call sites made from a `git grep` of one function name is not a proof of coverage, and the two sites
it missed were in the file that does the deleting.

**THE CLASSIFIER MUST MIRROR ITS READER'S ORDER.** `read_receipt` checks the request id FIRST and
`unclaimed` second; `classify_unreadable` tested `unclaimed` first. So a receipt that was BOTH
foreign and `unclaimed` came back `Illegal` — read as absence — and the broker claimed, launched,
and overwrote a file belonging to another request. The detail gave it away by naming the id check
rather than the state. The order now matches, and the foreign-receipt test covers the `unclaimed`
spelling too.

**AN UNKNOWN NESTED VALUE MUST NOT BE REPORTED AS AN UNKNOWN STATE.** The dogfood fix above replaced
serde's message whenever `state` was a string, which asserted a wrong cause for every other future
value: a receipt with an unknown `error.code` reported `its state "failed" is not one this build
knows`, about a state this build knows perfectly well. It also sent the operator to the wrong
repair, since `Unsupported`'s doc says "answered by a newer pmtui" and a receipt missing a required
field is not. The replacement is now gated on the state actually being unknown. This is the same
`unknown_state` check I had DELETED earlier in the change as a duplicate branch — the two arms were
identical then, so collapsing them looked right; what was actually needed was to make them differ.

**A HOLD THAT CANNOT BE RELEASED IS NOT A HOLD — AND THE FIRST FIX FOR IT WAS A NO-OP.**
`settle_without_row` answered `SpawnPhase::Done` on a hold, and `step_spawns` drops every `Done` job
from the queue while discovery runs once behind `recovered`, so the request was abandoned for the
life of the process. The fix returned `job.phase` instead — and `step_spawns` does
`std::mem::replace(&mut job.phase, SpawnPhase::Done)` BEFORE calling `advance`, handing the old
phase in as an argument. So the field is already `Done` in there, and reading it returned the exact
value the fix was written to avoid. A third review proved it two ways: an assertion at the top of
`advance` that `job.phase == Done` passed 257 tests, and mutating the line back to a literal `Done`
broke nothing. The phase is now PASSED IN, the shape `wait_for_registry` already used. The sibling
hold in `step_spawns` can leave the phase alone only because it `continue`s before that
`mem::replace` — generalising from it is what produced the no-op.

**AND THE `note_once` KEY SPLIT GUARDS NOTHING REACHABLE.** The three hold sites did share one key in
an insert-only set, so in principle the first silenced the others. In practice they cannot co-occur
for one request id: a discovery hold `continue`s before the job is queued, so the frame site never
sees that id, and the `settle_without_row` site is reachable only in a sub-millisecond race. The
split is kept because it is correct and free, not because it fixed an observed loss — the first
version of this entry claimed the latter.

**`exists()` FOLLOWS A SYMLINK AND `list_receipt_ids` DOES NOT.** `--status`'s dedup filter used
`Path::exists`, which is false for a DANGLING link, while the receipts arm lists by file name and
listed it anyway: one dangling `<id>.receipt.json` produced TWO entries for one request — an
`unreadable` one and an `unclaimed` one, the latter being exactly the positive "nothing picked this
up" claim an earlier review measured as harmful. Both sides now use `symlink_metadata`, the lstat
the request side already used.

**Alternative rejected.** Quarantine by rename: absence is exactly what re-enables dispatch. Also
rejected: a `#[serde(other)]` variant in `ReceiptState`, which loses the spelling and makes the
value writable; and deciding "unknown is terminal" in the broker, which would publish an outcome
over a child that may be paused or recoverable.

**Consequence.** A reader-first fix protects only readers that received it. An old installed binary,
or a downgrade, remains a WRITER rollout boundary that this does not close.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

