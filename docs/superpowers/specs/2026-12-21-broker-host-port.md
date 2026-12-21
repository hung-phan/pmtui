# The broker's host port

**Status:** proposed, not built. Written because the human asked to see the shape before any code,
and because the cross-socket handover fix was folded into this work — both touch the same machine.

## Why there is a port at all

Only a pmtui dashboard turns a staged spawn request into a child. A host whose dashboard is closed
stages requests that nothing ever launches; `spawn --status` now NAMES them (v0.4.6) instead of
answering `children: []`, which made the gap visible without closing it. Closing it means pmd runs
the broker when no dashboard holds the lease.

The broker is a non-blocking state machine on the dashboard's event-loop thread. A COPY of it in pmd
would drift, so the machine moves and its host becomes an interface.

## What the machine already is

`SpawnBroker` is already a struct holding every piece of the machine's own state: `jobs`,
`recovered`, `now_ms`, `dirty`, `noted`, `settled`, `lease`, `asked_to_stop`, `harvesting`, the last
sweep time. The arbitration also exists: `take_broker_role` holds `lease::spawn_broker_lock_path`,
an exclusive flock keyed on the registry, so "pmd brokers when no dashboard holds the lease" reuses
a mechanism rather than inventing one.

MOST OF THE ~45 `self.…` CALL SITES ARE THE MACHINE'S OWN. Counted, and this is the finding that
makes the work tractable: `update_child`, `wait_for_registry`, `prepare_worktree`,
`record_worktree`, `land_target_of`, `attach_action` and `observe_child` are defined in
`spawn_phases.rs`; `adopt_orphaned_rows`, `has_job`, `is_row`, `live_child_budget` and `note_once`
in `spawning.rs`. They travel WITH the machine. Only what is defined elsewhere is the port.

## The port, by what the host actually supplies

Four groups. The counts are call sites in `spawning.rs` + `spawn_phases.rs`.

FOUR THEMES, NOT FOUR METHODS — and counting `self.` calls has a BLIND SPOT that a review found:
it misses free functions. `create::reserve_new_session`, `create::fresh_standard_argv` and
`create::fresh_launch_bytes` are called without a receiver and so appeared in no count of mine.
Launch preparation is part of the port whatever the grep said.

1. **Reporting.** `shown_name` (12, from `naming.rs`) and `self.status = …` (12 across the two
   files, not the 24 an earlier draft of this spec claimed — double-counted), plus `record_status`,
   `log_line` and the machine's own `note_once`. A dashboard has a status bar; pmd has a log. One
   `Reporter` collapses them, but it must preserve THREE behaviours rather than one severity axis:
   log-only, status-bar, and persisted status. `note_once` is also once-per-process, which is a
   fourth.

2. **Terminals, BY ENDPOINT.** `agent_tmux` (the dashboard's own socket) and `managed_env`. This is
   where the cross-socket fix belongs: the port hands out a driver FOR A NAMED ENDPOINT, never "the
   host's own", so no site can silently probe the wrong server. `Driver::socket()` and
   `DriverForSocket` (both on the `receipt-socket-probe` branch) are the first half of this.

3. **Row lifecycle — and `session_ops` IS NOT REACHABLE FROM pmd.** `mod session_ops;` is private
   to the pmtui binary (`main.rs:92`), so "delegate to `session_ops`" is not a port, it is a move:
   shared row operations and launch preparation have to go BELOW both binaries, leaving the UI
   effects in pmtui. The earlier draft of this group also named three things wrongly: `retire`
   (`spawning.rs:632`) removes an expired REQUEST FILE via `spawn::remove_request`, not a row;
   `adopt_orphaned_rows` is internal recovery, not a lifecycle call; and `disable_row` is already a
   registry mutation. What is genuinely here is `remove_project`, and it carries host state with it
   — it clears per-row drafts and initial-message retries.

4. **Re-entrancy — TWO edges, and a boolean does not cover them.** `step_spawns:476` calls
   `refresh` after `dirty`; `finish_job_row:387` and `stop_cancelled_job:231` reach it through
   `remove_project` → `lifecycle.rs:547`. Only the second is recursive while the harvest is active,
   and the `harvesting` flag blocks a nested HARVEST — not nested discovery, not the orphan scan —
   while the outer `refresh` still renders from its pre-harvest registry snapshot. So the rule is
   ONE NON-REENTRANT BROKER TURN with no callbacks into the host's refresh, after which the host
   re-reads and renders the post-turn registry WITHOUT ticking the broker again. A deferred result
   has to carry the removed row keys, or the host must reconcile its caches from the new registry,
   because `remove_project` clears state the machine does not own.

5. **Admission, which is the input a move does not move.** `live_child_budget`
   (`spawning.rs:436`) reads `App.projects` — the previous frame's ProjectView cache — counts local
   spawned rows whose `session_live` is true, and adds the in-flight jobs. pmd has no such cache,
   and after a handover even the new dashboard's view can miss live children on the old socket, so a
   full complement of `Ready` children there plus new work here can exceed `MAX_LIVE_CHILDREN`. The
   port needs an endpoint-aware, broker-owned census of live and reserved children, or a snapshot
   supplied to it, shared across hosts. Recover existing launches BEFORE admitting new ones: an
   uncertain child must not read as a free slot.

## The launch endpoint, which this work must settle first

A tmux server OUTLIVES the dashboard that started it, and the broker lease is HANDED OVER when its
holder exits. So the next holder probes its own socket about a child running on the previous one;
`has-session` there exits non-zero and `is_alive` is `Ok(status.success())`, so a live child reads
as dead with no error to catch. `pmtui-codex` drove two real handovers and reproduced lost results,
not a stamp discrepancy. In the first, the DASHBOARD was killed before readiness and THE CHILD STAYED
LIVE: six seconds after the next dashboard came up, A's pane was still running while the receipt
already said `ended_without_result` naming B, and releasing the child did not change that answer.

RECORDING THE SOCKET ON THE RECEIPT IS NOT ENOUGH. `launch_child` commits the `Attempted` transition
to the REGISTRY (`update_child`), writes the receipt best-effort second, and launches third, and
`precheck` rebuilds a missing receipt FROM the row — so a dashboard dying in that gap leaves a row
whose endpoint is recorded nowhere. The endpoint belongs in `LaunchRecord`, written atomically with
the `Attempted` transition; the receipt's copy is migration evidence.

AND AN UNREACHABLE CHILD IS NOT LEFT ALONE. The new lease holder is the broker and the old server is
still locally reachable, so the existing cancel state machine runs against the attested endpoint:
probe there, TERM there, wait the grace, kill there, finalize by the existing result-wins rule. No
new response state, no clearing a pending marker on failure, no fabricated cancellation on timeout.
Only a genuinely uninspectable endpoint keeps intent with a NON-FINAL result and retries with
backoff. Stop bookkeeping is keyed by launch identity, not session name: a namesake on this socket
is not the job on that one.

### Which endpoint wins

The spec did not say, and the question is load-bearing. `Pending` IS ONLY A RESERVATION: the broker
that actually launches chooses its endpoint when it atomically transitions `Pending` → `Attempted`.

- **From `Attempted` onward a populated, MATCHING `LaunchRecord` wins** over a disagreeing receipt.
  Validate the request and row identity first, then repair the receipt and the attach argv from the
  row. Never relaunch on a disagreement.
- **With no row endpoint**, use a matching receipt that carries credible attempted-or-started
  evidence. A `Staged`/`Pending` receipt names the STAGING broker and is not launch evidence.
- **With no reliable evidence, the endpoint is UNKNOWN** — which is not local proof of death. Never
  combine fields from mismatched attempts, and never issue a destructive operation against a guessed
  endpoint. Legacy rows, missing records and rowless receipts each need their behaviour written
  down, and genuine absence must be distinguishable from inaccessibility.

Every reader of a terminal takes the endpoint, which is the list `pmtui-codex` gave and this spec
adopts: `recover_row`'s attempted probe, readiness capture, `attach_action` (`settle_without_row`
carries `previous.session` but still builds `-L self.socket`), the harvest's `is_alive` AND
`has_clients`, the final receipt, removal (`session_ops::remove` terminates with whatever driver it
is handed, and `remove_project` hands it this dashboard's), and `answer_orphan_receipts`, which
holds the receipt in hand yet probes only its own socket and so can falsely finalize a live rowless
job after the grace.

**DONE as of `launch-endpoint-v2`.** `LaunchRecord.socket` carries the endpoint, one resolver
answers for every reader and writer, `foreign_driver` is the only place that builds a driver for
another server, and `SpawnChild.endpoint` carries the answer to readiness, which has no row in hand.
REMOVAL IS INCLUDED, after all: a first pass deferred it on the argument that it merely failed to
kill, and a real two-socket review showed it kills the NAMESAKE on the wrong server and reports
success. `session_ops::remove` now refuses a row that names another server before anything is
killed or written; routing the kill to the right server is still group 3's move.

`Endpoint::Unknown` reaches the receipt as an EMPTY field and stops every destructive step.
→ `docs/decisions.md`, "an endpoint nothing names is not an endpoint known to be empty".

`is_alive` maps EVERY non-zero exit to `Ok(false)` and discards stderr, so `unwrap_or(true)` guards
only a failure to execute tmux at all. An endpoint that cannot be inspected is not an endpoint known
to be empty, and the two must not share an answer.

## Order of work

1. `LaunchRecord` carries the launch endpoint, written with the `Attempted` transition, plus the
   precedence rule above. A legacy row has none; the fallback is deliberate and documented.
2. Every terminal reader takes the endpoint — recovery, readiness, harvest, attach, removal and the
   orphan sweep.
3. The cancel state machine runs against the endpoint, bookkeeping keyed by launch identity.

**STEP 1 DOES NOT STAND ALONE, and an earlier draft of this spec claimed it did.** Storage cannot
stop a single wrong probe; only step 2 does, and only if EVERY recovery, readiness and harvest path
uses the address. Step 2 fixes the first repro. Step 3 fixes `Ready` + cancel. There is no point
between them at which cancellation is independently safe, so do not claim one.

4. The `Reporter` group, mechanical once its three behaviours are named.
5. One non-reentrant broker turn, with the host re-reading afterwards.
6. pmd runs the machine when no dashboard holds the lease.

Steps 1 to 3 are the bug. Steps 4 to 6 are the extraction. The human chose to do them together
because the first three make the endpoint explicit everywhere, which is the coupling the extraction
has to break anyway.

## The lease is EXCLUSION, not preference and not eligibility

`take_broker_role` requires `dashboard_owner_nonce` today and keeps the flock for the process's
life. So if pmd ever takes it headlessly, a later dashboard CANNOT reclaim it merely by appearing.
Before step 6 — not after — decide whether pmd stays incumbent, yields when a dashboard returns, or
runs only on opt-in, and define what authority it has to run staged work while no UI is open. This
does not block steps 1 to 3; it does gate finalizing the host API and enabling pmd at all.

The rehearsal for that step is therefore `A exits → pmd acquires → dashboard B returns`, not only
`A → B`.

## Tests this needs that do not exist

- A cross-socket handover AT CAPACITY, which is the admission hole above.
- The five-children case asserting one final answer each AND the resulting view and registry AND one
  advancement per frame — not merely that recursion depth reached zero.
- `A exits → pmd acquires → dashboard B returns`.

## What is still NOT decided

Whether pmd should broker on a host where a dashboard is merely closed rather than absent. And the
lease is still keyed on the registry alone: this spec makes the handover safe rather than preventing
it.
