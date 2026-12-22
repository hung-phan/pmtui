# Forget a row without deleting its work

**Status**: designed, not built. REVISED after an independent review refuted its central claim and
proved, with a probe, that the predicate values the first version required would DELETE A WORKTREE.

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

- Removes the registry row.
- KEEPS the worktree, the branch, the job log, the result and the runtime state directory.
- Does NOT kill, terminate, or probe any terminal. A forgotten child may still be running, and the
  whole point is that nobody knows.
- Tells the parent something TRUE: tracking ended, the outcome is unknown, here is where the work is.
- Is EAGER and DURABLE: it writes the receipt before it drops the row, by the same write-order rule
  as the cancel path — the answer first, the state change second, because a dropped row with no
  receipt leaves a parent polling for ever.
- NEVER quarantines by rename. Absence is what re-enables dispatch.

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

**AND TWO SITES `is_job_terminal` DOES NOT REACH.** `settle_without_row` ("No row names this request"
— literally the post-forget shape) and `put_receipt`/`record_outcome` do not consult the predicate at
all. `update_child(...).ok()` swallows "the row is gone" into `None` and `put_receipt` writes
unconditionally, so a job still in `SpawnPhase::Readiness` at forget time gets `ready` written over
`forgotten`, with `session: None`, and the parent resumes polling a child nobody tracks. Forget must
either REFUSE while a job is in flight for that request, or those two must check the disposition
before writing. Both read from the code, neither executed.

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
   unclearable. Assert the row is gone, the checkout is present, and the receipt says `forgotten`.
2. Forget a row whose child is DEMONSTRABLY STILL RUNNING on a live tmux server. Assert no kill, no
   `terminate`, and the pane still alive afterwards.
3. A parent polling `--wait` on a forgotten request stops at once, exit 1, `tracking_ended`.
4. A dispatch replay under a forgotten id does NOT make a second child.
5. `spawn --status` lists it as `forgotten` with the locator.
6. Forget twice is exit 0 both times. NOT "writes the receipt once" — `write_receipt` is an
   unconditional atomic replace with no read-before-write, so that would need a guard that does not
   exist. And the second call finds NO ROW, so it must answer from the receipt alone, which the
   surface rule "refuses a row with no launch" would refuse if read literally. Those two bullets
   contradicted each other in the first version; the rule is now "refuses when there is neither a row
   nor a receipt".
7. **NOTHING MAY OVERWRITE A `forgotten` RECEIPT** — one test per path, because four were found:
   `job_terminal_answer`, `write_cancel_receipt`, `settle_without_row` and `put_receipt`. This
   REPLACES the first version's "the harvest never produces `forgotten`", which was the wrong
   direction and untestable informatively: nothing but the new verb constructs the variant, so the
   grep was the whole test. Its "drive a full sweep over a row in every launch state" was also not
   achievable — `fixture()` hard-codes `LaunchState::Started`, the candidate filter requires
   `Started` plus a `Ready`/`OutcomeUnknown` outcome so three of four states never reach
   `finish_job_row`, and `sweep()` calls only `retire_finished_jobs` while three of the four
   overwrite paths live elsewhere.
8. One test per row of the reader table above. That table now has nineteen rows and is a CEILING on
   coverage, not a floor — the first version's twelve missed every path in item 7.
9. Forget while a job is in flight for that request (`has_job` true), `--cancel` on a forgotten id,
   and `spawn --status` after `retire()` has reaped the request file.

## Limits stated out loud

- **THE BUDGET GOES THE OTHER WAY, and the first version of this document had the sign backwards.**
  `live_child_budget` is `MAX_LIVE_CHILDREN - (live + jobs.len())`, and `live` counts row VIEWS,
  rebuilt from the registry every refresh. Drop the row and the seat is RELEASED, not leaked. So a
  forgotten child keeps running, keeps its tmux session and keeps spending tokens while the ceiling
  no longer counts it: forget N live children and the dashboard starts N more on top, for a real
  concurrency of `MAX + N`, unbounded in N. That contradicts `spawning.rs`'s own "the global budget
  bounds how many children RUN", and "a human's verb, not the harvest's" does not touch it — a person
  forgetting five live children silently raises the ceiling by five with nothing on screen saying so.
  A leak would have been the conservative failure; this is the permissive one. UNRESOLVED: either
  count forgotten-but-live children against the ceiling, or require a second confirmation to forget a
  child that still answers. Do not build the verb before deciding which.
- It does not fix row 2 by itself. Refusing an unsafe removal is a separate change that becomes
  defensible once this exists.
- `ReceiptState` gains a value, so an OLDER reader fails to parse a forgotten receipt entirely. That
  is the writer rollout boundary `docs/decisions.md`'s "a receipt a reader cannot interpret is not an
  absent one" names and does not close — but a reader that received THAT change now HOLDS on it
  rather than re-dispatching, which is the behaviour this one depends on. Shipping forget before that
  reached users would have meant a forgotten receipt re-dispatching on an old parent.
