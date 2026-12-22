# Forget a row without deleting its work

**Status**: NOT BUILDABLE AS WRITTEN. Three revisions, three independent reviews, three refuted
central claims. Do not implement from this document until the five gates below are closed. The design
goal is still right and the defect it names is still real; what keeps failing is this document.

**The record, because it is the most useful thing here.** Each revision fixed the last one's central
claim and introduced a new one:

- **v1** required `is_job_terminal: false`. A review PROVED with a probe that this deletes a git
  worktree — the `#209` defect, reintroduced by the document written to avoid it.
- **v2** fixed that and was built on DELETING the registry row. Its budget bullet had the sign
  backwards, and its reader table missed nine readers, every one a call-graph neighbour.
- **v3** (after the mechanism was set to MARK the row) claimed a kept `forgotten` row is safe in the
  harvest sweep because `job_terminal_answer` returns `Some(Forgotten)` and
  `answer_retires_the_row(Forgotten)` is false. **That claim is false three times over**, and the
  review that found it also found nine to twelve further missing readers:
  1. The sweep's FIRST branch is `if self.cancel_asked(&row) { stop_cancelled_job(…); continue; }`
     (`spawn_harvest.rs:94-101`). That path never consults `is_job_terminal`, issues `request_stop`
     then `terminate`, and on a clean worktree calls `retire_row` → `drop_row`, which prunes the
     checkout. So a pending cancel plus a forget kills the child and deletes the work, while the
     receipt still says "here is where the work is". The author had read those exact lines two wakes
     earlier.
  2. `job_terminal_answer` returns `Ok(None)` when no parent requests directory is listed
     (`:705-707`) — which is true for a parentless orphan, i.e. defect 1, the row this verb exists
     for. No protection at all in its own motivating case.
  3. The guard runs through `receipt_proves_this_child`, which requires `receipt.session.is_some()`
     (`spawning.rs:1241-1247`). This document specifies the forgotten receipt's `state`, `error.code`
     and `work` and says NOTHING about `session`. With `session: None` the whole chain answers
     `Ok(None)`. And a receipt that DOES carry it unlocks `endpoint_of`'s fallback, which is what
     makes (1) reachable for the rows the sweep used to skip.

  v3 also promised "does NOT kill, terminate, or probe any terminal" while the sweep runs
  `observe_server` before `finish_job_row` every pass (`:139-143`), so a forgotten row is probed once
  per refresh for ever, and `note_server_doubt` logs about a row the human asked to stop hearing
  about.

**The five gates, from that review.** None is closed:

1. **Name where the mark is stored, and prove it.** `ProjectEntry` has no such field. `enabled =
   false` is re-enabled by `record_outcome` (`spawn_phases.rs:1013`), and makes the row an
   `is_staged_spawn` adoption candidate whose `recover_row` writes a `Launching` receipt over
   `forgotten`. A NEW field is erased by any older pmtui or pmd that takes the write lease, because
   serde ignores unknown fields and `Registry::update` rewrites the whole file — a worse rollout
   boundary than the `ReceiptState` one this document does name.
2. **Specify the receipt's `session`**, and the endpoint consequence both ways.
3. **Guard or refuse the harvest's cancel arm.**
4. **Decide what `job_terminal_answer` does when no parent is listed.**
5. **Say where the list filter lives.** `live_child_budget` counts `self.projects`, and
   `self.projects` IS the drawn list, so filtering in `refresh` releases the seat and destroys the
   reason for marking, while filtering at the render site leaves a hidden row holding a selection
   index that `j`/`k` can land on. Acceptance item 11 is one sentence here and a wide change there.

**What survived all three reviews.** The predicate values (`is_final: true`, `is_job_terminal: true`),
the budget mechanism, and acceptance item 10. Everything else is open.

**What the first version got wrong, kept here because the mistake is the lesson.** It required
`is_job_terminal: false`. That routes `Forgotten` into `job_terminal_answer`'s "no durable answer"
branch, so `finish_job_row` writes a fresh receipt over it and retires the row — which prunes the
worktree. That is precisely the `#209` defect, reintroduced by the document written to avoid
repeating it. It also claimed `is_final && !is_job_terminal` was a shape only `Ready` had; it is
shared by `Ready`, `NeedsAttention` AND `OutcomeUnknown`, which is a third of the final states, and
both lists were open in front of the author. And its table was assembled by name-grep after opening
with a paragraph about not doing that: every one of the nine readers it missed is a call-graph
neighbour rather than a name match.

## The defect

Two `docs/review-backlog.md` rows are both blocked on one missing verb.

1. **A row that nothing can clear.** `remove` refuses a row whose launch got past `pending` when no
   record names its server, so a row written by a build before `LaunchRecord.socket` existed can be
   cleared by no means at all — the harvest will not retire it either, for the same reason. The
   refusal is deliberate: the version that dropped the row anyway published `cancelled` naming the
   REMOVING server, pruned a running child's clean worktree and purged its output, measured by
   `pmtui-codex` over real tmux on 2026-12-21.
2. **An unsafe manual removal that cannot be refused.** `reach_for_removal` compares socket NAMES
   only and ignores `terminate`'s result, so it retired a job the harvest had deliberately retained
   while the original pane stayed alive. Refusing a removal the operator explicitly asked for is only
   defensible if there is something else they can do instead, and there is not.

So the product's answer to "I am done tracking this, leave the work alone" is currently either a
refusal with no alternative, or a deletion.

## What forget is, and is not

FORGET ENDS TRACKING. It does not end the child, and it does not touch what the child produced.

- MARKS the registry row and KEEPS it. It does not remove it. → "the row is kept" below.
- KEEPS the worktree, the branch, the job log, the result and the runtime state directory.
- Does NOT kill, terminate, or probe any terminal. A forgotten child may still be running, and the
  whole point is that nobody knows.
- Tells the parent something TRUE: tracking ended, the outcome is unknown, here is where the work is.
- Is EAGER and DURABLE: it writes the receipt before it marks the row, by the same write-order rule
  as the cancel path — the answer first, the state change second, because a marked row with no
  receipt leaves a parent polling for ever.
- NEVER quarantines by rename.
- Does NOT re-enable dispatch. Versions one and two said "absence is what re-enables dispatch"; with
  the row kept there is no absence, and a replay under a forgotten id is answered from the durable
  receipt instead. Acceptance item 4 is unchanged in what it requires and changed in what satisfies
  it.

It is a HUMAN's verb. Nothing automatic may call it: the automatic harvest is where a machine
deletes a checkout without anyone asking, and this exists precisely because that went wrong.

## Why a new state, and the cost of one

The receipt contract has no state for "abandoned, whereabouts unknown" as distinct from "stopped".
`cancelled` is wrong — it asserts something stopped the child, and the measured defect above is
exactly a `cancelled` receipt naming the wrong server. `outcome_unknown` is wrong too: it means
readiness could not see the terminal twice and the retirement sweep is about to replace it, so a
parent reads it as "wait for the sweep". Forget has no sweep coming.

So: `ReceiptState::Forgotten`, with `error.code: ErrorCode::TrackingEnded`.

### `Forgotten` IS A DURABLE ANSWER, so it is job-terminal

| Reader | Required | Default | Compiler catches a mistake? | Default already right? |
|---|---|---|---|---|
| `ReceiptState::ALL` (`spawn/receipt.rs`) | present | absent | no — and the length assertion that exists is `ErrorCode::ALL`'s, which cannot detect a variant missing FROM `ALL`; nothing in Rust can | no |
| `is_final` | **true** | false | no | **no — false means a parent polls for ever** |
| `is_job_terminal` | **true** | false | no | **no — see below; this is the one that deletes** |
| `answered` (`spawn_cli.rs`) | true | follows `is_job_terminal` | no | yes, once the row above is right — NO EDIT NEEDED |
| `answer_retires_the_row` (`spawning.rs`) | false | false | no | yes — and now actually REACHED |
| `proves_staged` (`spawning.rs`) | true | true (`!= Claimed`) | no | yes |
| `job_terminal_answer` (`spawn_harvest.rs`) | treat as durable | overwrite + prune | no | **NO — the data-loss site** |
| `write_cancel_receipt` (`session_ops.rs`) | treat as durable | writes `cancelled` over it | no | no, fixed by `is_job_terminal` |
| `--cancel`'s early return (`spawn_cli.rs`) | return the receipt | writes an orphan cancel marker nothing clears | no | no, fixed by `is_job_terminal` |
| `settle_without_row` (`spawn_phases.rs`) | must not write | writes `outcome_unknown` over it | no | **NO — needs its own guard** |
| `put_receipt`/`record_outcome` (`spawn_phases.rs`) | must not write | writes `ready` over it | no | **NO — needs its own guard** |
| `answer_orphan_receipts` (`spawn_harvest.rs`) | skip | skips (`!= Ready`) | no | yes — the one site that already protects a rowless receipt |
| `discover_spawn_requests`'s settled/`retire` | settled | settled, then REAPS the request file after `RETENTION_SECS` | no | yes, but see the `--status` consequence below |
| `receipt_attests_a_launch` (`spawning.rs`) | either | does not attest | no | yes |
| `status_word` (`spawn_status.rs`) | "tracking ended" | — | **YES**, exhaustive | — |
| `exit_code`, `state_name` (`spawn_cli.rs`) | 1 / `forgotten` | — | **YES**, exhaustive | — |
| `session_cli::exit_code` | 0 via `state: "done"` | catch-all `_ => 1` on a STRING | no | this is the exit code `--forget` itself returns, and there is no distinct 1 for "no such id" |
| `classify_unreadable`'s re-parse (`spawn/files.rs`) | — | an OLDER build holds | no | yes — and that hold is what this change depends on |
| `skills/pmtui-spawn/SKILL.md` | its own bullet | the "any other state" catch-all, which asserts a WRONG CAUSE for a same-build receipt | no | safe enough to ship late |

**THE DELETING SITE, PROVEN.** `job_terminal_answer` is documented as "the DURABLE answer this job
already has, which a later pass must not replace" and ends in
`receipt.state.is_job_terminal().then_some(receipt.state)`. With `false`, a forgotten receipt answers
`None`, `finish_job_row` writes over it, and on `Done` + attested calls `retire_row` → `drop_row`,
which prunes the worktree and purges the state dir. A probe using `OutcomeUnknown` — which has the
first version's exact predicate shape, so this site cannot tell it from `Forgotten` — produced:
state overwritten to `Done`, row dropped, worktree gone.

`answer_retires_the_row: false` does NOT guard this. It is consulted at one place, INSIDE
`if let Some(answered) = answered`. With `is_job_terminal: false` that branch is never entered. The
first version read the predicates as independent rows when one is gated behind the other.

**SO: `is_job_terminal: true`.** That puts `Forgotten` in the cell `needs_human`, `failed` and
`ended_without_result` already occupy — answered, durable, row kept, nothing pruned — which is not a
novel shape at all. `answered`, `answer_retires_the_row`, `job_terminal_answer`, `write_cancel_receipt`
and `--cancel` then all need NO edit, which is strictly less code than the first version proposed.

The tension worth stating: the predicate's doc says "True once a JOB's own work has ended", and forget
does not end the work. But its job at every call site is "does this hold a durable answer that must
not be replaced", and `Forgotten` answers yes. Rename or split the predicate if the name grates — do
not ship `false`. `src/spawn/tests/receipt.rs` pins the exact list, so the flip is test-visible rather
than silent.

**AND TWO SITES `is_job_terminal` DOES NOT REACH.** `settle_without_row` and
`put_receipt`/`record_outcome` do not consult the predicate at all, so a job still in
`SpawnPhase::Readiness` when its request is forgotten gets `ready` written over `forgotten`, and the
parent resumes polling a child nobody tracks. Forget must either REFUSE while a job is in flight for
that request, or those two must check the disposition before writing.

THE REASON HERE WAS VERSION TWO'S AND IS NOW WRONG, which a review caught as a self-contradiction
against the marking bullet further down. Version two said `update_child(...).ok()` swallows "the row
is gone" into `None`, and that the overwrite arrives "with `session: None`". Under marking the row is
PRESENT, so `update_child` succeeds and the session is there. The conclusion survives the mechanism
change; this explanation of it does not. Two further corrections from that review: `settle_without_row`
is simply NOT ENTERED while a row exists, so "must not write" overstates it — and it stays unentered
only because the mark leaves `spawned_by` and `launch.request_id` untouched, which is the SAME
requirement the budget needs, not a second one. And `record_outcome` mutates the ROW as well as the
receipt (`spawn_phases.rs:1010-1016`), so a guard that covers only `put_receipt` is not enough.

## The surface

```
pmtui session --forget <id> [--host H] [--json]
```

- Refuses only when there is neither a row nor a receipt — nothing is tracking anything and nothing
  ever was.
- Refuses a CHILD JOB of another session? NO — a job row is exactly what row 1 is about. It refuses
  nothing on the grounds of kind.
- A remote row's write belongs to its host, so `--forget` on a remote row is delegated to that host's
  `pmtui session`, below the remote arm like every other write. → `docs/DESIGN.md`, "Lifecycle".
- Exit codes follow the `session` table: 0 done including already-forgotten, 1 no such id, 2 usage.

It also PRINTS AND PERSISTS the artifact locator — the worktree path, the branch, and the state
directory — because an operator who forgets a row and loses the path has lost the work in every way
that matters. Persisted in the receipt's `work`, printed on the command's own line.

## Acceptance

Each of these must keep the worktree, the branch and the log:

1. Forget a row whose launch is past `pending` with no recorded server — row 1's case, today
   unclearable. Assert the row is MARKED and still present, that it no longer appears in the session
   list, that the checkout is present, and that the receipt says `forgotten`. Versions one and two
   asserted the row was gone; under marking that assertion would pass for a verb that deleted the
   work, so it is replaced by the two halves that distinguish them.
2. Forget a row whose child is DEMONSTRABLY STILL RUNNING on a live tmux server. Assert no kill, no
   `terminate`, and the pane still alive afterwards.
3. A parent polling `--wait` on a forgotten request stops at once, exit 1, `tracking_ended`.
4. A dispatch replay under a forgotten id does NOT make a second child.
5. `spawn --status` lists it as `forgotten` with the locator.
6. Forget twice is exit 0 both times. NOT "writes the receipt once" — `write_receipt` is an
   unconditional atomic replace with no read-before-write, so that would need a guard that does not
   exist. Under marking the second call finds the row STILL THERE and already marked, which is a
   simpler second-call shape than version two's "finds no row, so it must answer from the receipt
   alone"; the rule "refuses when there is neither a row nor a receipt" still holds and is now
   reachable only when neither was ever created.
7. **NOTHING MAY OVERWRITE A `forgotten` RECEIPT** — one test per path, because four were found:
   `job_terminal_answer`, `write_cancel_receipt`, `settle_without_row` and `put_receipt`. Under
   marking, `settle_without_row`'s test changes shape rather than going away: assert the path is NOT
   ENTERED, because a row always names the request now. `put_receipt` keeps its original test. This
   REPLACES the first version's "the harvest never produces `forgotten`", which was the wrong
   direction and untestable informatively: nothing but the new verb constructs the variant, so the
   grep was the whole test. Its "drive a full sweep over a row in every launch state" was also not
   achievable — `fixture()` hard-codes `LaunchState::Started`, the candidate filter requires
   `Started` plus a `Ready`/`OutcomeUnknown` outcome so three of four states never reach
   `finish_job_row`, and `sweep()` calls only `retire_finished_jobs` while three of the four
   overwrite paths live elsewhere.
8. One test per row of the reader table above. THAT TABLE IS STILL INCOMPLETE, and saying "nineteen
   rows is a CEILING on coverage" repeated version one's mistake at a larger number. A third review
   named nine to twelve further readers, every one a call-graph neighbour rather than a name match,
   and they must be in the table before any test list is believed:
   `cancel_asked`/`stop_cancelled_job`; `parent_to_answer`/`parent_requests_dir`;
   `receipt_proves_this_child`/`receipt_is_about`; `record_outcome`'s row write;
   `recover_row`/`row_receipt`/`promote`; `adopt_orphaned_rows`/`is_staged_spawn`; the renderer plus
   the selection and hit-region index space; `message --list` and the remote fleet reader;
   `retire_finished_jobs`'s `observe_server` probe and `note_server_doubt`; `endpoint_of`'s receipt
   fallback; and pmd's own `enabled` sweep (`src/daemon/mod.rs:272`, `:276`, `:359`;
   `src/daemon/row.rs:52`), which keeps driving a forgotten Autopilot row for ever.
9. Forget while a job is in flight for that request (`has_job` true), `--cancel` on a forgotten id,
   and `spawn --status` after `retire()` has reaped the request file.
10. **A forgotten row still counts against `MAX_LIVE_CHILDREN` while its session lives.** Forget a
    live child at the ceiling and assert the next dispatch is still refused for budget — this is the
    reason the row is kept, so it is the one acceptance test whose absence would let the whole point
    be lost silently. Assert the complement too: once that child's session is gone, `session_live`
    goes false and the seat is released without the row being deleted.
11. **A forgotten row is not drawn in the session list.** Assert it by COUNTING rows on a seeded
    dashboard, not by searching for a name — a name search passes against a row that is drawn but
    truncated off-screen.

## Limits stated out loud

- **THE BUDGET — ANSWERED, AND IT IS WHY THE ROW IS KEPT.** The first version had the sign backwards.
  `live_child_budget` (`src/bin/pmtui/app/spawning.rs:597`) is
  `MAX_LIVE_CHILDREN - (live + jobs.len())`, and `live` counts row VIEWS filtered on
  `host.is_none() && spawned_by.is_some() && session_live`, rebuilt from the registry every refresh.
  Deleting the row RELEASES the seat, so forget N live children and the dashboard starts N more on
  top: a real concurrency of `MAX + N`, unbounded in N, contradicting `spawning.rs`'s own "the global
  budget bounds how many children RUN".

  The two candidate answers were not independent of the delete-or-mark question, which is what the
  earlier version of this bullet missed: **a deleted row leaves nothing to carry the liveness fact.**
  Counting forgotten-but-live children is impossible under delete and free under mark. That is the
  whole argument, and it decided the mechanism rather than the other way round. Resolved 2026-12-22:
  mark the row, keep `spawned_by`, and `session_live` continues to answer for the seat. The budget
  needs NO new code.

  SAID CAREFULLY, because an earlier draft of this bullet said it carelessly: `docs/DESIGN.md:122`
  rules that "Any future ceiling must count LIVE children, never rows", and the draft's phrasing — "a
  deleted row cannot be counted by a function that counts rows" — reads as sanctioning the opposite.
  It does not. The filter counts `session_live` views; the row is the CARRIER of that fact, not the
  unit being counted. Nothing here changes `DESIGN.md:122`, and an implementer must not read it as
  licence to count rows. A change to that rule would need its own `docs/decisions.md` entry, which
  this is not.

- **WHAT MARKING DISSOLVES.** Two hazards in the reader table exist only because the row vanishes,
  and a kept row removes them rather than guarding them:
  - `settle_without_row` ("No row names this request" — version two called that "literally the
    post-forget shape"). Under marking a row always names the request, so the path is not entered.
  - `answer_orphan_receipts`. The conclusion holds and THE REASON GIVEN HERE WAS WRONG: it is not
    "there is no rowless receipt" — a forgotten row can still be removed with `d` afterwards, which
    produces exactly that. It is the `state != ReceiptState::Ready` guard at `:219`, which skips a
    `forgotten` receipt whether or not a row exists. The table's own cell said this correctly and
    this prose replaced a right reason with a wrong one; acting on the wrong one would licence
    deleting that guard.

  It retires HALF of the "refuse while a job is in flight, or make those two check the disposition"
  requirement, and an earlier draft of this bullet claimed all of it. `put_receipt`/`record_outcome`
  is NOT dissolved. Version two's reasoning there was that `update_child(...).ok()` swallows "the row
  is gone"; under marking the row is present, so `update_child` SUCCEEDS and `put_receipt` still
  writes unconditionally. A job still in `SpawnPhase::Readiness` when its request is forgotten gets
  `ready` written over `forgotten` either way. That guard is still needed, and acceptance items 7 and
  9 still require it.

- **WHAT MARKING ADDS, and it is the one thing to get right.** A kept row is still a harvest
  candidate: the candidate filter takes `launch.state == Started` with an outcome of
  `Ready | OutcomeUnknown` (`spawn_harvest.rs:79-87`) and is deliberately NOT filtered on `enabled`
  (`:88`, pinned by `restoring_a_readable_receipt_lets_the_same_dashboard_finish_the_held_job`), so
  disabling a forgotten row does not keep it out of the sweep. Traced through, the predicates this
  document already chose handle it: `job_terminal_answer` returns `Some(Forgotten)` because
  `is_job_terminal` is true, `answered` is therefore `Some`, and `answer_retires_the_row(Forgotten)`
  is false, so `finish_job_row` returns having done nothing. The sweep visits a forgotten row every
  pass and leaves it alone. The cost is one receipt read per forgotten row per pass, which is the
  same cost a held row already pays.

  **THE PARAGRAPH ABOVE IS FALSE AND IS KEPT AS THE RECORD.** A review traced it: the trace through
  `finish_job_row` is correct in isolation, but the sweep reaches `finish_job_row` only past three
  things this document did not account for — the cancel arm that bypasses it, the parent gate that
  makes it answer `None`, and `receipt_proves_this_child`'s `session` requirement. See the status
  block at the top for all three with line numbers. A guard IS needed; the claim that the existing
  predicates suffice was the third central claim of this document to be refuted.

  The new work is therefore BOTH a guard and the mark itself: the row needs a durable forgotten
  marker, and the session list must stop drawing it while the budget keeps counting it. Those two
  pull in opposite directions on purpose — invisible to the human, still visible to the ceiling — and
  `self.projects` being both the budget's input and the drawn list is why gate 5 is not a detail.
- It does not fix row 2 by itself. Refusing an unsafe removal is a separate change that becomes
  defensible once this exists.
- `ReceiptState` gains a value, so an OLDER reader fails to parse a forgotten receipt entirely. That
  is the writer rollout boundary `docs/decisions.md`'s "a receipt a reader cannot interpret is not an
  absent one" names and does not close — but a reader that received THAT change now HOLDS on it
  rather than re-dispatching, which is the behaviour this one depends on. Shipping forget before that
  reached users would have meant a forgotten receipt re-dispatching on an old parent.
