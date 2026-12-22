# An unreadable receipt is not an absent one

**Status**: BUILT and merged as `d88eff3` (#209), plus the two acceptance items below that it did not
cover. Four rounds with `pmtui-codex`; every claim below about the code was read in the tree at
`3c59daf`.

**What this document got wrong, for the next reader.** The table of nine call sites below is
INCOMPLETE: there were eleven, and the two it missed were both in `spawn_harvest.rs` — one of them
`job_terminal_answer`, the guard that authorizes retiring a row and pruning its worktree. Two
independent reviews found it after the holds had already shipped. An enumeration built from a grep of
one function name is not a proof of coverage.
→ `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent one".

## The defect

A spawn receipt is how a parent learns what became of its child. It crosses VERSIONS: a child's
dashboard writes it, a parent's CLI reads it, and the two can be different builds. `ReceiptState`,
`ErrorCode` and `NextActionKind` are closed serde enums (`src/spawn/receipt.rs`), so a value a reader
has never heard of fails to deserialize **the whole receipt**. `read_receipt` then returns `Err`.

Nine call sites collapse that `Err` into "there is no receipt":

| Site | What it then does |
|---|---|
| `spawning.rs:476` | `Ok(None) \| Err(_) => false` — the request is not "unfinished", so discovery queues it as FRESH |
| `spawn_phases.rs:109` | `settle_without_row` sees no proof the request ever staged, and with `claim` calls `self.claim(job)` — it RE-STAGES |
| `spawn_cli.rs:455` | a replay under the same id finds no previous answer, so it is not a conflict and not final |
| `spawn_cli.rs:483`, `:506`, `:646` | the CLI reports as though nothing had been recorded |
| `spawn_status.rs:151` | `.ok().flatten()?` inside a `filter_map` — the entry is INVISIBLE, from the one command whose job is to say what became of each child |
| `spawning.rs:1107`, `session_ops.rs:1172` | read a child's record and find none |

So: a receipt a reader cannot parse becomes a second child doing work the first already did. No new
wire format is needed to reach it — a truncated or partially written file does it today.

`checkpoint.rs:72` and `worker/result.rs:16,:26` already use `#[serde(other)]`. The project knows the
pattern and applied it to what a worker writes; the one type that crosses versions does not have it.

## The shape, as `pmtui-codex` specified it

A READ-SIDE DISPOSITION, separate from the job lifecycle: `missing` / `understood` / `unsupported` /
`unreadable`. Only `Ok(None)` is absence.

- A present but unreadable receipt RESERVES its `(parent, request_id)`. Leave the bytes, the request,
  the row and the files intact. Do not enqueue, resume, claim, publish a failure over it, clear a
  pending cancel, or run terminal cleanup on that evidence.
- The disposition is never serialized back over the original receipt, and is never `is_final` or
  `is_job_terminal` evidence for the broker. Tomorrow's state might mean paused or recoverable.
- "Unknown is terminal" holds for an OLD CALLER'S automatic retry loop only: stop re-asking, exit 1,
  say the receipt cannot be interpreted. Never "the job is running".
- Keep the raw state spelling for diagnostics. A bare `#[serde(other)]` loses it — which is why the
  catch-all belongs in the disposition and not in `ReceiptState`.
- An unknown nested `error.code` must not obscure a known final state; show it generically. An
  unknown `next_action` is NOT executed. Reject an unknown schema only when the semantic contract
  cannot be understood.
- `--status` stays a listing, and gains an unreadable/unsupported entry. Today's test deliberately
  asserts the invisible behaviour.

### The hold is re-read on the frame that ACTS

`step_spawns` (`spawning.rs:562`) runs discovery ONCE, behind `if !self.spawn.recovered`, then every
frame does `std::mem::take(&mut self.spawn.jobs)` and advances each phase directly. A hold evaluated
at discovery is therefore evaluated once, for items queued BEFORE the receipt changed, and the next
frame acts on them without reading the file again. A check inside `put_receipt` is too late: the row
may already have moved or the launch already gone.

### Repair, and what must not be done

Support retrying the read, an upgrade, and restoring a verified backup. Do NOT quarantine by rename:
absence is exactly what re-enables dispatch. No destructive repair verb in this change. If an operator
later wants replacement work, that is an explicit new request after reconciliation — never automatic,
and never called safe merely because the old bytes are corrupt. Nor is the hold a permanent settled
cache entry: restoring the receipt or upgrading the reader must let normal processing resume.

## Acceptance

Each of these must make ZERO launches and ZERO receipt rewrites:

1. Row gone, original request present, receipt carries a future state.
2. The same, with the request file garbage-collected, then a same-id dispatch replay.
3. Malformed bytes rather than an unknown state.
4. A future nested `error.code`, and a future `next_action`.
5. A receipt whose `request_id` names a different request.
6. A future NON-TERMINAL state — an implementation that finalizes everything unknown fails here.
7. **The discovery-to-launch gap**: stage a VALID request, replace its receipt with a future
   non-terminal state, step the SAME broker. Assert no launch, no phase or registry advance, and a
   BYTE-IDENTICAL receipt. Then restore the staged receipt and assert exactly ONE launch. The
   byte-identical assertion is what catches a hold that refuses to launch and rewrites the file
   anyway.

Then restore to a valid `Ready` or `Done` on the same actor and confirm normal processing resumes.

**All eight are covered.** 1-3, 5 and 6 by the broker and CLI tests in `#209`; 7 by
`a_receipt_that_becomes_unreadable_between_two_frames_stops_the_launch`; 4 by
`a_future_nested_value_does_not_claim_the_state_is_unknown` (`src/spawn/tests/disposition.rs`) and
`a_receipt_with_a_future_next_action_offers_a_parent_no_command_to_run`; and the restore by
`restoring_a_readable_receipt_lets_the_same_dashboard_finish_the_held_job`.

AN UNKNOWN `next_action` CANNOT BE EXECUTED BECAUSE NOTHING EXECUTES ONE. pmtui writes its own and
the single production reader PRINTS it as `; next: <argv>`; an unknown `kind` fails the whole-receipt
parse, so the command refuses and the parent is offered no argv at all. That shape is what satisfies
the item — the test pins the printing, which is the part a person could act on.

## Limits stated out loud

- A reader-first fix protects only readers that received it. An old installed binary, or a downgrade,
  remains a WRITER rollout boundary that this does not close.
- `src/spawn/files.rs:235` deliberately rejects a receipt carrying `unclaimed`, because putting that
  value in `ReceiptState` made it deserializable and a review measured the harm. Changing that
  `ensure!` is its own decision with its own test, not part of a disposition refactor.
