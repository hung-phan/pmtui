# Forget a row without deleting its work

**Status**: designed, not built. Written against the tree at `350cfeb`. Every claim about the code
below was read there, and the reader table was built by grepping for `ReceiptState` AND by reading
each predicate — because the last spec's table was built the first way alone and missed the two sites
that delete.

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

### THE READER TABLE, and the two that default WRONG

`src/spawn/receipt.rs`'s predicates are `matches!` lists. A new variant is not in them, so it
answers FALSE by default and the compiler says nothing. That is how `Unclaimed` broke `proves_staged`
— five readers absorbed it silently and the sixth was wrong. Each row below is a required answer and
each needs its own test.

| Reader | Required | Default | Caught by the compiler? |
|---|---|---|---|
| `ReceiptState::ALL` | present | absent | no — it is a hand-kept literal with a length assertion |
| `is_final` | **true** | false | NO. False means a parent polls for ever. |
| `is_job_terminal` | **false** | false | yes by luck, not by design — assert it |
| `answered(state, kind)` | **true**, both kinds | false, via `other => other.is_job_terminal()` | NO. False means `--wait` runs to its deadline. |
| `answer_retires_the_row` | **false** | false | yes by luck — retiring is what prunes the worktree |
| `proves_staged` | **true** | true, it reads "not `claimed`" | yes by luck — and true is right: a forgotten id is never re-staged |
| `status_word` (`spawn_status.rs`) | "tracking ended" | — | YES, exhaustive match |
| `job_state_word` (`spawning.rs`) | a word | "finished", via `_ =>` | NO. Its comment says the arm is unreachable from `finish_job_row`, which stays true. |
| `exit_code` (`spawn_cli.rs`) | **1** | — | YES, exhaustive on `CliState::Receipt(_)` |
| `state_name` (`spawn_cli.rs`) | `forgotten` | — | YES, exhaustive |
| `skills/pmtui-spawn/SKILL.md` | its own bullet | the "any other state" catch-all | no — and the catch-all is SAFE here, so this is the one that can ship late |

`is_final: true` with `is_job_terminal: false` is the combination that has never existed before.
Check every site that pairs them; `Ready` is the only other state with that shape, and for a JOB it
means "still running", which is the opposite of what forget means. Any reader that treats
`is_final && !is_job_terminal` as "still running" is a defect this change creates.

## The surface

```
pmtui session --forget <id> [--host H] [--json]
```

- Refuses a row with no launch (nothing is tracking anything).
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
6. Forget twice is exit 0 both times and writes the receipt once.
7. The harvest never produces `forgotten` — grep plus a test that drives a full sweep over a row in
   every launch state and asserts no receipt carries it.
8. One test per row of the reader table above, asserting the required answer rather than the default.

## Limits stated out loud

- A forgotten child keeps running and keeps its tmux session. Forget does not reclaim the seat in
  `MAX_LIVE_CHILDREN` either, because the row is gone and the budget counts rows — so forgetting a
  live child leaks a seat until someone ends it by hand. That is a worse failure than the one it
  fixes ONLY if forget is used routinely, which is why it is a human's verb and not the harvest's.
- It does not fix row 2 by itself. Refusing an unsafe removal is a separate change that becomes
  defensible once this exists.
- `ReceiptState` gains a value, so an OLDER reader fails to parse a forgotten receipt entirely. That
  is the writer rollout boundary `docs/decisions.md`'s "a receipt a reader cannot interpret is not an
  absent one" names and does not close — but a reader that received THAT change now HOLDS on it
  rather than re-dispatching, which is the behaviour this one depends on. Shipping forget before that
  reached users would have meant a forgotten receipt re-dispatching on an old parent.
