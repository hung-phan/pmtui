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

1. **Reporting — the single biggest lever.** `shown_name` (12, from `naming.rs`) and
   `self.status = …` (24 assignments across the two files) are "name a row for a human" and "put one
   line where a human will see it", plus `record_status`, `log_line` and the machine's own
   `note_once`. A dashboard has a status bar; pmd has a log. ONE `Reporter` with `name_of(row)` and
   `say(level, text)` collapses this group, and it is the difference between a port of ~20 methods
   and a port of four.

2. **Terminals, BY ENDPOINT.** `agent_tmux` (the dashboard's own socket) and `managed_env`. This is
   where the cross-socket fix belongs: the port hands out a driver FOR A NAMED ENDPOINT, never "the
   host's own", so no site can silently probe the wrong server. `Driver::socket()` and
   `DriverForSocket` (both on the `receipt-socket-probe` branch) are the first half of this.

3. **Row lifecycle.** `retire`, `remove_project`, `disable_row`, `adopt_orphaned_rows`. pmd must not
   grow a second implementation of removal: these delegate to `session_ops`, which the CLI already
   shares, so the port names them rather than reimplementing them.

4. **Re-entrancy — ONE call, and the hazard.** `refresh`. The `harvesting` flag exists because
   retiring a row calls `refresh`, which calls the harvest again; five children finishing together
   re-entered it four levels deep. pmd has no `refresh`, so this cannot be copied: the port must
   make "the rows changed" an explicit return value the host acts on, not a callback the machine
   invokes. Doing it the other way is how the flag came to be needed.

## The launch endpoint, which this work must settle first

A tmux server OUTLIVES the dashboard that started it, and the broker lease is HANDED OVER when its
holder exits. So the next holder probes its own socket about a child running on the previous one;
`has-session` there exits non-zero and `is_alive` is `Ok(status.success())`, so a live child reads
as dead with no error to catch. `pmtui-codex` drove two real handovers and reproduced lost results,
not a stamp discrepancy: a child killed before readiness kept running while its receipt already said
`ended_without_result` naming the NEW dashboard, and releasing it did not change that answer.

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

Every reader of a terminal takes the endpoint, which is the list `pmtui-codex` gave and this spec
adopts: `recover_row`'s attempted probe, readiness capture, `attach_action` (`settle_without_row`
carries `previous.session` but still builds `-L self.socket`), the harvest's `is_alive` AND
`has_clients`, the final receipt, removal (`session_ops::remove` terminates with whatever driver it
is handed, and `remove_project` hands it this dashboard's), and `answer_orphan_receipts`, which
holds the receipt in hand yet probes only its own socket and so can falsely finalize a live rowless
job after the grace.

`is_alive` maps EVERY non-zero exit to `Ok(false)` and discards stderr, so `unwrap_or(true)` guards
only a failure to execute tmux at all. An endpoint that cannot be inspected is not an endpoint known
to be empty, and the two must not share an answer.

## Order of work

1. `LaunchRecord` carries the launch endpoint, written with the `Attempted` transition. A legacy row
   has none; the fallback is deliberate and documented.
2. Every terminal reader above takes the endpoint. This step pays for itself even if nothing else
   lands, because it is the lost-result bug.
3. The cancel state machine runs against the endpoint, bookkeeping keyed by launch identity.
4. The `Reporter` group, which is mechanical once named.
5. `refresh` becomes a return value rather than a callback.
6. pmd runs the machine when no dashboard holds the lease.

Steps 1 to 3 are the bug. Steps 4 to 6 are the extraction. The human chose to do them together
because the first three make the endpoint explicit everywhere, which is the coupling the extraction
has to break anyway.

## What is NOT decided here

Whether pmd should broker on a host where a dashboard is merely closed rather than absent — the
lease answers "who", not "whether". And the lease is still keyed on the registry alone: this spec
makes the handover safe rather than preventing it.
