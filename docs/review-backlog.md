# Open review findings

Findings a review confirmed and nobody has fixed yet. Tick a row when it lands, and DELETE it once
its decision entry exists — a row that survives its own fix is a row the next reader re-derives.

**The 2026-12-08 whole-repo review is fully cleared.** Eight subsystem reviewers against
`rust-skills` and `AGENTS.md`, then a skeptic that re-read every claim: 24 confirmed plus 2 found
while fixing, 5 rejected. All 26 landed across PRs #80-#87 and the batch below them, and their
rows are gone along with their `docs/decisions.md` entries.

That review's own stated gaps still apply, and nothing here closes them: it ran no tests, used no
real tmux, no coverage run, `app/` yielded 2 findings over 24 files (possibly a shallow pass), and
test code was not reviewed.

Everything still open was found AFTER it — by the reviews of the fixes themselves, or by running
the suite. Several are deliberately recorded rather than fixed, because the fix is a design
question with its own evidence to gather; each says so in its own `Fix` line.

## observed, not yet diagnosed (29)

- [ ] **a remote-row refusal leaves no overlay, so Esc QUITS the dashboard** · `measured from a second
  machine`
  - **Claim, MEASURED 2026-12-23** — on a remote row, `e` (decider engine + model) and `w` (worker
    model) correctly REFUSE and name the host: "the decider engine + model belongs to devbox — press
    Enter to open am-scratch-renamed there…". But the refusal is only a status line; no overlay
    opens. So `Esc`, pressed to dismiss the message, falls through to the dashboard's quit binding.
    The laptop `pmtui` lost its dashboard exactly that way while running the remote-write tests.
  - **Why it matters more than it looks** — the refusal INVITES a keypress ("press Enter to open …"),
    so a human is already reaching for the keyboard, and `Esc` is the natural "no thanks". The two
    keys are not in that row's keybar, which makes the refusal a surprise in the first place.
  - **Fix** — unknown, and it is a design question rather than a patch: either the refusal opens a
    dismissable surface, or `Esc` stops quitting while a refusal is the current status. Do not
    special-case `Esc` for these two keys alone — every "belongs to <host>" refusal has this shape.


- [ ] **`src/state/turn_signal.rs:20` · `TURN_SIGNAL_LAG_MAX`** · `an absolute lifetime lag calls a
  healthy session broken, and then blames the harness`
  - **Claim** — `turn_signal_health` compares a LIFETIME turn-byte count against a lifetime
    `report_generation` with an absolute slack of 5. Both counters are monotonic and normally advance
    1:1, so the gap never shrinks in steady state: six missed turn-end events over a session's whole
    life classify it `Partial` for ever. This repo's own fixture comment records a live shape of
    "661 signals against 668 reports" (`src/doctor/tests/checks.rs:1334-1338`) — a 1% shortfall that
    classifies `Partial`.
  - **The consequence is a MISATTRIBUTION, not just a bad label.** At the report-debt ceiling,
    `drive.rs:591-594, 628-632` replaces the generic wording with a `StopKind::Capability` stop
    reading "has fired only {turns} times across {reports} reports, so pmd misses most turn ends …
    restart the session". At 661/668 that sentence is false on its face, and the session reached the
    ceiling because the AGENT went quiet — so the human is told the harness is broken and to restart,
    which fixes nothing and loses the session. It recurs at every ceiling for that session's life.
  - **Why it survives** — it is a diagnostic wording-and-threshold defect, not a scheduling bug:
    nothing loses work or interrupts an agent. The existing test
    `a_ceiling_reached_with_an_intermittent_turn_hook_names_the_shortfall`
    (`awaiting_report_exit.rs:343-359`) uses 1 against 20, where the wording is honest, so the shape
    its sibling comment cites is untested.
  - **Fix** — a proportional or windowed comparison. The absolute slack was sized for a notification
    landing after its own turn, not for lifetime drift, so widening the constant is the wrong move.
    Found by a read-only investigation on 2026-12-23, handed over by the laptop `pmtui`.

- [ ] **`src/doctor/checks.rs:302, 451-457`** · `pmd doctor warns about a hook the scheduler ignores
  for that engine`
  - **Claim** — `inspect_turn_signal` takes no engine, though the caller holds `expected_engine`
    (`checks.rs:195`) and the ledger carries `engine` (`job.rs:120`). So `pmd doctor` warns "turn-end
    hook is firing for only some turns … restart the session" on CODEX rows, where `drive.rs:619-621`
    makes pmd disregard that signal by design and codex's notify is documented as not dependable.
    Every doctor test for this check seeds `Engine::Claude` (`checks.rs:1345, 1355`), so the codex
    case is untested.
  - **Fix** — pass the engine through and skip or reword the check for codex. The engine is already
    at the call site, so it is close to a one-liner plus a test.

- [ ] **`src/worker/launch.rs:722` · the codex notify hook** · `a missed notify loses the conversation
  id, and the next launch starts a NEW conversation`
  - **Claim** — codex reports its conversation id only through `notify`, and pmd adopts it on every
    tick (`mod.rs:520-530`). If the one real turn's notify is missed, nothing is ever written, so
    `resolve_conversation_id` falls through to `mint_or_fresh` → `Resume::Fresh`
    (`session.rs:172-232`): the relaunch starts a FRESH codex conversation instead of resuming.
    `docs/decisions.md:1645` calls the id "the costly half".
  - **Why it survives** — PR #186 fixed the FOREIGN-id direction (a title thread overwriting the
    session identity) and deliberately did not touch the absent-id one. Read, not reproduced.
  - **Fix** — unknown, and it needs a measurement first: how often a real codex session misses its
    first notify. The laptop `pmtui` has offered an interactive codex in a trusted scratch repo,
    which is the instrument for exactly this.


- [ ] **`src/bin/pmtui/app/spawning.rs` · `live_child_budget`** · `a job held after it was queued is
  reported only in a log line`
  - **Claim** — a job held on an unreadable receipt keeps its queue slot for ever, and
    `live_child_budget` subtracts `self.spawn.jobs.len()`. So `MAX_LIVE_CHILDREN` held jobs stop
    spawning for EVERY project on the host, with one `note_once` line to explain it. The on-screen
    `deferred` count does not include held jobs, so the dashboard does not say why nothing starts.
    Found by an independent reviewer of the receipt-disposition change.
  - **DO NOT "FIX" IT BY EXCLUDING HELD JOBS FROM THE BUDGET — that breaks the ceiling.** For a job
    held at a PRE-LAUNCH phase (`Discovered`, `Claimed`, `Staged` with `launch_state: pending`) the
    seat is a genuine reservation: the frame hold leaves the phase untouched, so when the receipt
    becomes readable `advance` resumes that exact phase and the job launches. Exclude those and
    discovery admits N more, they launch, the N held ones release and launch, and
    `MAX_LIVE_CHILDREN` is exceeded by N.
  - **That is NOT a universal, and the first version of this row wrongly stated it as one.** The
    frame hold runs for every job whatever its phase, so a job held at `Readiness` or a post-launch
    `Staged` ALREADY has a live child — counted once in `live` and again in `jobs.len()` at
    `spawning.rs`. For those the seat is a double-count, not a reservation. Over-conservative is the
    safe side and the budget site cannot cheaply tell pre- from post-launch, so the behaviour stands;
    the JUSTIFICATION had to be narrowed, because advice an agent can disprove in one reading is
    advice that gets the whole row ignored. Corrected after an independent review refuted it.
  - **THE OPEN DEFECT IS THAT A HELD SEAT IS NEVER RECLAIMED.** No deadline, no expiry, and nothing
    in `step_spawns` drops it. With `MAX_LIVE_CHILDREN` (16) such jobs, spawning stops for EVERY
    project on the host, permanently. Reachable without malice by downgrading pmtui with jobs in
    flight. "Should the budget exclude held jobs?" is answered no; "does a held seat need a release?"
    is NOT answered, and the first version of this row deleted the second question along with the
    first. They are not the same question.
  - **Why it survives** — releasing the seat means deciding what a held job IS: not live, not
    finished, not re-queueable. That is a design question with its own evidence to gather, and the
    spec rules out quarantine-by-rename, so there is no "clear it and move on". Separately, the
    REPORTING gap remains for a job held in the FRAME loop:
    a job held at DISCOVERY now has its own count and status line, but one held after it was already
    queued has only a `note_once` line. Counting those needs a second counter in `step_spawns`, in a
    different function, racing discovery for the one status line there is — more machinery than the
    rarer case warrants.
  - **Fix** — none for the budget; see above, and do not "fix" it. For the reporting: a second
    counter in `step_spawns` whose status loses to discovery's, or a shared counter on
    `self.spawn` that both sites add to and one line reports. Worth doing only if a frame-held job
    is ever actually seen in use. The discovery half landed —
    `docs/progress.md`, "a held request now appears on screen".

- [x] **`src/bin/pmtui/spawn_cli.rs` · `run_cancel`** · `a false "never asked for" on an unreadable
  requests directory` — FIXED; `docs/progress.md`, "a command that could not look does not get to
  say what you did". Delete this row once its decision entry exists.
  - **Claim** — with the requests directory unopenable, `read_receipt_disposition` answers `Missing`
    (by the deliberate "a read that could not even look is not a receipt" rule) and
    `request_file_present` is also false, so `--cancel` returns `invalid_argument`, "this session
    never asked for request X, so there is nothing to cancel" — a positive false claim, without ever
    attempting the write that would have produced the honest `request_unwritable`. PRE-EXISTING; the
    new comment in `read_receipt_disposition` asserts the caller's own next write covers this, which
    holds for discovery, `settle_without_row` and the dispatch form but NOT for this one.
  - **Why it survives** — the honest answer needs `run_cancel` to distinguish "no request" from
    "could not look", which is a third state its refusal does not have today.
  - **Fix** — have `run_cancel` stat the directory before claiming the session never asked, and
    report `request_unwritable` when it cannot be read. Correct the comment either way.

- [ ] **`src/models/tests/codex.rs:30`** · `the model-discovery probe fails once under a full run`
  - **Claim** — `discovers_models_from_successful_command` failed once in a full `cargo test` with
    "probe failed" and an empty stdout, then passed 2 of 2 alone and 2 of 2 in full runs afterwards.
    It re-invokes the test binary as a CHILD process (`discovery_probe`), so it is in the same family
    as the `ETXTBSY` and fixed-socket-name flakes: a test that depends on spawning something while
    the rest of the binary is spawning too.
  - **Why it survives** — seen once, and the three flakes found today all came from the same shape
    rather than from the code under test; but it is a UNIT test, so CI's `tests` job can hit it and a
    red `tests` job blocks a release gate the way v0.3.11's did.
  - **ITS PRESCRIBED FIX WAS ALREADY IN THE TREE** (checked 2026-12-23). `codex.rs:30` already
    formatted both stdout AND stderr, and `.output()` captures stderr by default, so stderr was
    never the gap. The row was written without reading the assertion. What the one observed failure
    could not say is HOW the child died: a non-zero exit with EMPTY stdout, where libtest writes its
    own failure summary to stdout, so an ordinary child assertion would have left something there.
  - **Fix — DONE: the assertion now prints `output.status`**, which renders `signal: 9` or
    `exit status: 101` and separates a signal or abort from an assertion. The deeper "why did
    `codex` fail" is NOT reachable: `codex::discover` is documented best-effort and collapses every
    error and the stub's stderr into an empty `Vec`, so surfacing it would change that signature,
    its `claude` sibling, and the autopilot cache.

- [ ] **`src/bin/pmtui/tests/pmd.rs:744`** · `a FIXED socket name under a parallel test run`
  - **Claim** — `start_pmd_beside_starts_the_sibling_and_names_each_failure` failed once in a full
    `cargo test` with `Failed("socket pm-start-b belongs to another registry")` where it expected
    `Failed("could not locate pmd")`, then passed 3 of 3 alone and 2 of 2 in full runs afterwards.
    The socket name is a literal shared by the whole test binary, and the single-instance lock is
    keyed on it, so a sibling thread holding that name reorders which failure this one reaches.
  - **Why it survives** — it is a UNIT test, so CI's `tests` job can hit it and a red `tests` job
    blocks a release gate the way v0.3.11's did; but it has been seen exactly once, and the fix is
    the same per-process naming the `fleet.rs` flake needed, not a behaviour change.
  - **THE PRESCRIBED FIX CANNOT WORK, checked 2026-12-23 by reading the lock paths.** A per-process
    socket suffix changes nothing here, because neither lock this test takes is keyed on the socket
    NAME alone. `daemon_lock_path(registry, socket)` is registry-scoped and the registry is in the
    test's own `tempdir`; the owner lock is the path the TEST passes, `dir.path().join("owner.lock")`,
    also in that tempdir. Both are already unique per run. The only socket-global lock in `lease.rs`
    is `socket_owner_lock_path`, and `start_pmd_beside` does not use it — it takes `owner` as an
    argument. So the row's own evidence and its own fix do not meet.
  - **What the failure actually says.** `belongs to another registry` is returned when
    `try_acquire(owner)` answers `Ok(None)`, which `lock_outcome` produces only on `EWOULDBLOCK` —
    another open file description holds that exact path. `flock` is per-description, so a second
    `try_acquire` on one path blocks even WITHIN this process; the four calls here are sequential and
    each guard is dropped, so that needs a concurrent holder of a path inside this test's tempdir,
    which nothing else should be able to name.
  - **FIXED 2026-12-23, and my own correction above stopped one step short.** I wrote that a
    concurrent holder "should not be able to name" that tempdir path. It does not need to: it
    INHERITS the descriptor from a fork. `daemonctl.rs` now uses `acquire_with_retry`, which also
    closes a PRODUCTION hazard the row never suspected — `App::ensure_daemon` passes the real
    `socket_owner_lock_path` through that same bare `try_acquire`, so a transient made it answer
    "belongs to another registry" and start NO daemon. `pmd` already retried on that exact path.
    → `docs/decisions.md`, "a contended lock is not a live owner, on pmtui's side too".

- [ ] **`src/tmux/real.rs` · `terminate`, `request_stop`** · `a destructive step opens its own connection`
  - **Claim** — a probe and the kill that follows it are SEPARATE tmux invocations, so the kill can
    reach a different server than the one the probe cleared: a socket path is an address, and the
    server behind it can change between the two calls. The pane PID lookup a `TERM` does is the same
    shape. Raised by `pmtui-codex` on 2026-12-22 beside the incarnation design, as a hazard in
    today's code rather than in the fix.
  - **Why it survives** — it needs the server behind a path to change between two calls microseconds
    apart, which in normal operation means a human relocating a live socket. One connection fixes
    the observation race only; binding the MUTATION to the answering server is a separate property.
  - **Fix** — carry the answering server's identity from the probe into the destructive call and
    refuse when it cannot be bound, rather than reconnecting by path. → `docs/decisions.md`,
    "publishing an outcome and pruning its files are two authorities".
  - **THE BOUND KILL IS EXPRESSIBLE, and `pmtui-codex` MEASURED IT on 3.6a** (2026-12-22), which
    answers the open question of whether `StillRunning` can be killed on the server that was
    identified. ONE connection: `if-shell -F` testing BOTH `pid` and `start_time`, a true branch of
    `kill-session -t =<child> ; display-message -p KILLED`, a false branch of
    `display-message -p MISMATCH`. The three measured outcomes: a wrong start time gives rc 0,
    `MISMATCH`, and the target still ALIVE; the correct pair with an absent target gives rc 1 and no
    marker; the correct pair on a server whose only session is the target gives rc 0, `KILLED`, and
    the next invocation reports no server. **REQUIRE rc 0 AND THE POSITIVE MARKER** — rc 0 alone also
    occurs on mismatch, so the exit code is not the answer. A client invocation that prints identity
    and then kills unconditionally is NOT a guard. Encode exact targets in tmux syntax and validate
    the numeric fields. This binds to the server INCARNATION only; it does not distinguish a recreated
    same-name session on that same server. If a target vanishes before the bound kill, re-observe for
    a MATCHING absence before any cleanup, and never accept a raw `AlreadyGone` from an unverified
    responder. → `docs/decisions.md`, "a kill nobody answered is not a kill".
  - **REPRODUCED INDEPENDENTLY on this devbox** (tmux 3.6a, server pid 617032), all three cases
    identical, with a `keeper` session holding the server up: wrong `start_time` printed `MISMATCH`
    at **rc 0** with the child ALIVE; the correct pair against `=nosuch` printed
    `can't find session: nosuch` at rc 1 with no marker; the correct pair against `=child` printed
    `KILLED` at rc 0 and the child was gone. So the rc-0-on-mismatch hazard is measured twice on two
    machines, and it is the reason the marker — not the exit code — is the guard.
  - **A ROW THAT CANNOT BE VERIFIED STAYS UNREMOVABLE, AND THAT IS THE SHIPPED ANSWER.** Asked
    directly whether refusing `Unverifiable` leaves a legacy row permanently unremovable through
    ordinary `remove`, `pmtui-codex` answered yes, say it explicitly, and ship the refusal anyway:
    retain the row, the checkout, the branch, the runtime state and the parent receipt, and NAME what
    was kept and its paths in the refusal. Two alternatives were offered and BOTH REJECTED — an
    address-only fallback for rows with no recorded identity, and a human "remove anyway" confirmation
    — on the same ground: neither supplies the missing identity, and while an operator may consent for
    their own row, the NAME may identify someone else's live terminal. The refusal must not advise a
    relaunch and must not guess or backfill identity from whoever occupies the address now. This does
    NOT require building the refused forget verb.
  - **AND THE ROLLOUT MUST BE SCOPED, or it strands NEW chat children.** `pmtui-codex`, same answer:
    broker-launched chat children deliberately carry no recorded incarnation, so an unconditional
    "a launched row with no identity is unverifiable, therefore refuse" rule hits every NEW chat row,
    not only legacy jobs. Recording identity at `launch_interactive` is the other way out and it was
    already designed, reviewed and REFUSED — → `docs/decisions.md`, "a chat child records no server
    incarnation, and that is correct", whose backlog row #223 removed — so the guard must be scoped to
    rows that carry an incarnation by design. Keep non-broker rows and never-attempted
    reservations a distinct policy. A matching launch-bound RECEIPT that already recorded the
    incarnation for that same attempt is historic evidence that may be validated and used; the current
    occupant of the address is not, and must never be backfilled from.
  - **THE SCOPE BOUNDARY ALREADY EXISTS IN THE DATA, so this needs no new concept** (read 2026-12-22,
    not run). `spawn_step` records the launch's own reported identity (`real.rs:570`,
    `parse_server_identity`), and `launch_interactive` deliberately reports `None`
    (`spawn_phases.rs:606`). So `launch.server: Option<String>` IS the scope: `Some` means the row
    carries an incarnation by design and may take the verified path; `None` means a chat child, and a
    row with no launch record at all means a plain `n` session or a never-attempted reservation. Both
    of the latter keep today's path, which for `remove` is now the `Killed` guard. The job half is
    also where the cost is: the automatic harvest deletes a checkout with nobody asking, and it
    handles jobs only. `a_launch_records_the_server_its_own_new_session_reported`
    (`tests/spawn_broker.rs:1006`) already pins the one write the whole rule rests on.


- [ ] **`tests/integration/` (29 sites)** · `the same ETXTBSY shape, unmeasured`
  - **Claim** — 15 files under `tests/integration/`, `stubs.rs` and `pmtui_fixture.rs` among them,
    write an executable stub with `std::fs::write` plus `set_permissions(0o755)` and then run it,
    which is exactly the race measured in the library and binary targets on 2026-12-22.
  - **Why it survives** — that target runs `--test-threads=1`, so it forks far less than the two
    parallel targets that DID fail, and it has never been observed failing this way. Converting it
    would rest on a measurement it did not produce.
  - **Fix** — when one of them flakes with `Text file busy`, give the integration target the same
    `make_executable` (a third copy, or a test-only export both targets can reach) and convert all
    29 at once. → `docs/decisions.md`, "a stub nobody can exec yet is not a failure".

- [ ] **`spawn_harvest.rs`** · `nothing attests that a server ENDED, so a lone job keeps its row`
  - **Claim** — the prune now waits for a `Liveness::Gone`, and a job that was the only session on
    its server never gets one: that server exited with its last pane, so every later frame reads
    `Unasked`. The parent is answered, but the row stays listed and disabled with its worktree,
    branch and state dir, under a status line about a terminal nothing will ever confirm. Raised by
    a review subagent (F6) against the fix itself.
  - **Why it survives** — in ordinary use the agent server hosts the user's other terminals and
    answers `Gone` on the next frame, so the strand needs a server that had nothing else on it; and
    `d` still clears it, with full authority, because a human asked. The alternative is the measured
    data loss. `pmtui-codex` showed a second read of the same unreachable socket cannot separate
    "that server ended" from "that socket moved", so the second route is not a second probe.
  - **Fix** — find evidence of an ended server that is not a reread of its socket, or let the orphan
    sweep reach a row whose receipt is already final. → `docs/decisions.md`, "publishing an outcome
    and pruning its files are two authorities".

- [ ] **`src/tmux/real.rs:205`** · `the done-signal is written by the process whose death it attests`
  - **Claim** — `job.done` has been promoted from "the exit code, read after a server attested the
    death" to "the proof of death", and it lives in the row's state dir under `row.root`, which the
    job's own agent can write: its prompt names that root for landing. A job that writes `0` there
    while still running, on a frame where its endpoint does not answer, reproduces the data loss the
    streamed-result fix closed. Raised by a review subagent (F4).
  - **Why it survives** — it needs the agent to write a file nothing asks it to write, and the
    prune now waits for an attested `Gone` regardless, so the worst case is a premature ANSWER
    rather than a deleted checkout. `spawn_step` bounds the file to a launch, not to the wrapper —
    the code comment should not say "launch-bound proof" as if those were the same.
  - **The concrete consequence, from a second read** — `DoneSignal::Corrupt` counts as finished, and
    the real `wrapper_script` cannot produce a non-numeric value, so a `Corrupt` signal can only have
    been written by something that is not the wrapper. In `observe` that direction is conservative; in
    the harvest it is the destructive one. The `attested` split bounds it: `Corrupt` plus `Unasked`
    gives `attested = false`, so such a row gets a WRONG published answer and keeps every file.
  - **Fix** — if this matters, the wrapper must write somewhere the job cannot, or sign what it
    writes.
  - **The `{done}.code` note is ANSWERED and carries nothing** (checked 2026-12-22, read not run).
    `spawn_step` does clear only `{done}` (`real.rs:527`), but the wrapper's own
    `echo $? >{done}.code` TRUNCATES, and it always runs: it is `;`-separated after `{cmd}`, so even
    a command the shell cannot find reaches it with 127. So a stale `.code` is overwritten before
    `code=$(cat {done}.code)` reads it one line later, and `rm -f` clears it after. The same holds
    for `{done}.tmp`, which `printf >` truncates before `mv -f`. The only way to skip the write is
    the shell dying mid-group, and then the read does not happen either. Nothing to fix; the rest of
    this row — that the signal lives where the job's own agent can write it — still stands.

- [ ] **`src/tmux/real.rs` · `terminate`** · `a live but EMPTY server makes a kill an error`
  - **Claim, MEASURED on tmux 3.6a** — a server that is up with no sessions answers `kill-session -t
    pm-absent` with exit 1 and `no current target`, which names no session and matches no absence
    predicate, so `terminate` falls through to `bail!`. `session_ops::remove` then refuses with "its
    terminal could not be stopped" for a row whose terminal demonstrably does not exist, and the row
    cannot be removed while that server stays up and empty. Found by an independent attack on the
    `Killed` patch; measured here, not inferred.
  - **Why it survives, and it is PRE-EXISTING** — `no current target` was never in
    `session_already_gone`, so `Result<()>` reached `remove` as `Err` before the `Killed` work too;
    only the old `let _ = terminate(...)` hid it. The safe direction is to refuse, and the state the
    row would be stuck in needs a server with zero sessions, which an agent host is not.
  - **DO NOT FIX IT BY ADDING THE SUBSTRING.** `pmtui-codex` refused that route on 2026-12-22: a
    diagnostic that names no target cannot be read as an absence, and a bare match lets tmux's own
    wording choose whether files get deleted. The fix is the identity-aware listing that `observe_server`
    already does — one connection that answers both "which server is this" and "which sessions does it
    have". → `docs/decisions.md`, "a socket path is an address, not a server process".

- [ ] **`job_engine/fallback.rs:86`, `job_engine/supervisor.rs:615, :672, :684, :696`** · `five decider
  reaps still act on Err alone (four, after `interrupt_advice` was examined and rejected)`
  - **Claim** — these branch on `terminate` returning `Ok` versus `Err`, so a `Killed::Unconfirmed`
    reads as success. Found by an independent attack on the `Killed` patch; the call sites were read,
    their behaviour was not run.
  - **FOUR, NOT TEN. AND THE 2026-12-22 CLAIM THAT `fork_core.rs` DOES NOT EXIST WAS WRONG** — that
    check used `src/bin/pmtui/app/fork_core.rs`, a path this row never gave, and a wrong path answers
    "no such file" exactly like a deleted one. The file is `src/bin/pmtui/fork_core.rs`, line 523 is
    real and destructive, and it is now GUARDED → `docs/decisions.md`, "a discard that proved nothing
    keeps the row". The original row named ten sites across four files as one class.
    `mod.rs:824, :828, :849, :852` are `abort` and `interrupt_advice`; `abort`'s two are now guarded
    → `docs/decisions.md`, "an abort that proved nothing records nothing". What is left is the
    decider-consult reaps. OF THE TEN, SIX HELD UP: four `supervisor.rs`, plus `fallback.rs` and
    `interrupt_advice`, both examined below.
  - **Why they survive, and it is a DIFFERENT COST from the guarded sites** — each reaps a
    short-lived supervisor consult. Acting on an unconfirmed kill leaks that pane and may repeat a
    decision. It does not destroy a checkout, answer a parent, or record a session's end, which is
    what made `remove`, the harvest cancel and `abort` worth guarding. `interrupt_advice` then writes
    `DeciderOutcome::Interrupted`, which is the closest of the five to a recorded end and is the one
    to look at first.
  - **INVESTIGATED 2026-12-23, AND `interrupt_advice` IS NOT WORTH GUARDING** (read, not run). It was
    the obvious next one — it is the only site of the five that writes an outcome — and the cost does
    not hold up. On an `Unconfirmed` kill it writes `DeciderOutcome::Interrupted { reason }` and drops
    the in-memory `advise` tracking. Both halves are defensible. The ledger claim is approximately
    TRUE from the engine's side, because the run really was abandoned; and nothing consumes a verdict
    the leaked consult might still produce, since the tracking that would read its done-signal is
    gone, so no wrong decision is acted on. The leaked PANE is bounded, though
    "self-healing" OVERSTATED IT and `pmtui-codex` corrected the wording: `OWNED_PREFIXES =
    ["pmsup-"]` means graceful shutdown and startup ATTEMPT to reap visible `pmsup-*` sessions on
    their REACHABLE socket, which is no guarantee at all about an unreachable original server. The
    consult's own shell `timeout` is the other bound. Guarding it would
    also make `abort` refuse more often, because `abort` calls it with `?` — a real cost against a
    weak benefit. Contrast `abort`, whose own doc says it stops the agent EDITING and which then
    records an end: that claim is simply false on an unconfirmed kill.
  - **The orphan sweep was a THIRD shape the original row missed, and it is now FIXED.**
    `daemon/reap.rs` counted an `Unconfirmed` kill as reaped. I recorded it as not worth fixing
    because the sessions came from `list_sessions()` on the same driver moments earlier;
    `pmtui-codex` refuted that — listing moments earlier proves only that the pane existed THEN.
    Both reapers now count only `Confirmed`. → `docs/decisions.md`, "a reaped count means a kill this
    process made".
  - **Fix** — the four `supervisor.rs` reaps, one at a time, each with its own evidence of what the
    wrong answer costs there. Do not widen the guard on the strength of `abort`'s reasoning, and do
    not start from `interrupt_advice`: it was already looked at and rejected above.

- [ ] **spawn_phases.rs:628, :845, src/tmux/activity.rs:348** · `three more readers collapse silence`
  - **Claim** — the attempted-spawn recovery finishes an `Attempted` launch as `outcome_unknown`
    and says "its terminal is gone" on a NAMED socket, stopping readiness recovery even if access
    returns; `tmux::observe` maps a negative boolean with no done-signal to `Orphaned`. Both read a
    two-valued probe. Raised by `pmtui-codex` alongside the three readers that were fixed, with the
    explicit warning that these have different effects from deleting a job and that the ~30
    `is_alive` callers must not be changed blindly.
  - **Why it survives** — neither answers a parent or deletes state, so neither is in the class the
    `Liveness` work was scoped to. `outcome_unknown` keeps the row enabled and `Orphaned` is a
    display state.
  - **`pmtui-codex` GAVE THIS ROW A CONCRETE CONSEQUENCE on 2026-12-23, at `supervisor.rs:672`.**
    That site receives `Observation::Orphaned`, and `tmux::observe` still turns `is_alive(false)` plus
    no done-signal into `Orphaned` INCLUDING when the socket could not be reached. So an unreachable
    socket abandons a decider consult BEFORE its deadline, escalates a question that was still valid,
    and increments `no_result_streak` — and three of those latch the decider off. That is more than a
    leaked pane, though still not lost worker data.
  - **AND THE FIX BELONGS AT OBSERVATION, NOT AT THE KILL.** `pmtui-codex` was explicit: distinguish
    "cannot observe yet" from "gone", retry within the EXISTING deadline, and once that deadline
    expires still escalate. DO NOT MAKE SUCCESSFUL REAPING A PRECONDITION FOR ESCALATION — waiting on
    a kill acknowledgement here strands an otherwise answerable decision, which is why the four
    `supervisor.rs` reaps are deliberately unguarded (see the row about them).
  - **Fix** — take them one at a time, each with its own evidence about what the wrong answer costs.

- [ ] **session_ops.rs** · `a launched row nothing can place cannot be removed at all`
  - **Claim** — `remove` refuses a row whose launch got past `pending` when no record names its
    server, so a row written by a build before `LaunchRecord.socket` existed can be cleared by no
    means at all: the harvest will not retire it either, for the same reason. The refusal is
    deliberate. The version that dropped the row anyway published `cancelled` naming the removing
    server, pruned a RUNNING child's clean worktree and purged its output, which `pmtui-codex`
    measured over real tmux on 2026-12-21.
  - **Why it survives** — "forget this row" is a verb this product does not have. Doing it safely
    means keeping the checkout, the branch and the runtime state, leaving the endpoint unknown, and
    telling the parent something true — and the receipt contract has no state for "abandoned,
    whereabouts unknown" as distinct from "stopped". Inventing one changes what every reader of a
    receipt must handle.
  - **Shipping anyway, deliberately** — reviewed and called on 2026-12-21: the refusal preserves the
    checkout, the output, the branch and both panes, while the alternative deleted a live checkout.
    A new launch persists its endpoint before launching, so this is a recovery exception rather than
    an ongoing state. What it costs is stated at the point of use now, not only here: the receipt
    says the child may still be running and its files are kept, and it offers no attach command.
  - **Fix** — a `--forget` verb plus an abandonment receipt state, or a recoverable tombstone. A
    forget is an explicit END TO TRACKING and is not a cancellation: it must preserve artifacts and
    be unambiguous to poll, status and replay.
    → `docs/decisions.md`, "retirement proves an exit, removal ends one".
  - **THAT VERB IS DESIGNED AND NOT BUILDABLE AS WRITTEN** (2026-12-22). Read
    [`2026-12-22-forget-a-row-without-deleting-its-work.md`](superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md)
    BEFORE starting: three revisions, three independent reviews, three refuted central claims, and
    five open gates listed at the top of it. The mechanism is settled as MARK the row rather than
    delete it, and the budget question that decided that is answered; what is not settled includes
    where the mark is stored, which breaks against `record_outcome`, `is_staged_spawn` and pmd's
    `enabled` sweep in three different ways.
  - **What this row's refusal now SAYS was fixed separately** (2026-12-22): the message named one
    loss, overstated it, and omitted two, and it was truncated by the status line before any of them.
    → `docs/decisions.md`, "a refusal names every loss it prevents, and leads with the id". The dead
    end itself is unchanged — that is what this row is still open for.

- [ ] **session_ops.rs** · `the files are purged outside the lease that protects the row`
  - **Claim** — `retire` revalidates the launch, and the leased `retain` checks it again, but the
    worktree prune and the state purge run BETWEEN those two reads and outside the lease, because
    `Registry::try_update` takes the same lock and it cannot be held across them. A session
    re-created at the same id and root inside that window would have its files cleared. Raised by
    `pmtui-codex` on 2026-12-21 as a code trace; not induced.
  - **Why it survives** — dropping the row FIRST and purging after would close it, but that breaks
    the stronger guarantee: a worktree that refuses to prune KEEPS the row, and a row already gone
    cannot be kept. `still_the_same_launch` narrows the window to the fs work rather than removing
    it.
  - **Fix** — a leased scope that can perform fs work and the registry write together, or an
    ordering that keeps the dirty-worktree guarantee without needing both.

- [ ] **message · a remote peer named, not its id** · `"gone from the list" hides the id`
  - **Claim** — `pmtui message --to <name>@<host>` for a live far session whose NAME is `<name>`
    exits 1 with "<name> is gone from the list". The skill says a name is refused with the id
    to use; across hosts it is not, so the sender believes the peer is gone. Measured 2026-12-19:
    the same session took the message at once by its id (`agent-manager@<host>`).
  - **Fix** — resolve or refuse a cross-host name the way a local one is: name the id.

- [ ] **src/bin/pmtui/tests/takeover.rs:268** · `the cleanup-test lock is sometimes held`
  - **Claim** — `takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock` panics
    "dashboard owns the cleanup-test lock": `takeover::claim` finds its own tempdir-scoped lock
    contended. Seen twice in about five parallel `cargo test` runs on 2026-12-19; 3/3 alone.
  - **Why it survives** — the lock path is scoped by a unique tempdir, so a second owner is not
    obvious. Untested suspects: a lease leaked by the preceding failing `claim`, or a lock fd
    briefly inherited by a child another test forks.
  - **FIXED 2026-12-23, and BOTH prescribed fixes were wrong.** The mechanism is the inherited
    descriptor already recorded under "a stub nobody can exec yet is not a failure": `flock` is held
    per OPEN FILE DESCRIPTION, and a child forked between an open and its drop keeps the lock until
    it execs. The test opens the same path twice in sequence, because the first `claim` fails inside
    `finish_acquire` on the directory it planted, and that drop-then-reopen is the window. Nothing
    has to NAME the path. `takeover::claim` now uses `acquire_with_retry`, as `wait_for_lock`
    already did on the same path. → `docs/decisions.md`, "a contended lock is not a live owner, on
    pmtui's side too".
  - **The `lsof` fix could not have worked**, and a duplicate row prescribing "its socket name is
    fixed" was wrong too — `pmtui_lock_path` hashes `registry\0socket` into the registry's own
    tempdir. The holder releases at `exec` microseconds later, so an `lsof` after the panic returns
    empty EVERY time and reads as a refutation. That duplicate row is merged into this one.

- [ ] **src/remote/tests/fleet.rs** · `a unit test that only fails inside the full parallel run`
  - **Claim, observed not diagnosed** — `remote::tests::fleet::a_far_side_that_refuses_latches_off_but_an_unreachable_one_does_not`
    failed in 2 of 4 consecutive `cargo test --lib` runs, then passed 6/6 run alone and 4/4 in full
    runs once the machine was quiet. Both failures landed while a `cargo build` of my own was
    competing for the machine.
  - **Why it matters** — it is a UNIT test with no real tmux, so CI's `tests` job can hit it, and a
    red `tests` job blocks a release gate the way v0.3.11's did.
  - **A THIRD**, `a_preview_lands_and_is_then_cached`, failed once on a cold `cargo test --lib fleet`
    (its capture wait is 2s) and passed 5/5 alone. Seen by the review of the preview-eviction change.
  - **A SECOND test in the same module** then failed the same way while a heavy gate ran in another
    worktree: `a_channel_keeps_the_far_sides_stdin_open`. Four observations now, two test names, all
    of them while this machine was loaded, none reproducible when it was quiet.
  - **Fix** — unknown. The shape matches the known `fork→exec` lease flake: a sibling
    `Command::spawn` in a parallel test transiently inherits a just-dropped fd. Next measurement is
    `--test-threads=1` versus default across many runs under load, which separates parallelism from
    load. That both names live in `src/remote/tests/fleet.rs`, which drives stub ssh child
    processes, is the strongest hint available.

- [ ] **src/tmux/dialog.rs** · `a mid-column wrap still hides a marker, and nothing records it`
  - **Claim** — `authority_text()` joins continuation rows with a space, which rebuilds a
    WORD-boundary wrap and never a mid-word one: ` Shall I pub` / ` lish the change now?` joins to
    `Shall I pub lish the change now?`, and the floor sees no `publish`. Measured by an independent
    review.
  - **Why it is low** — both CLIs word-wrap, so this needs a pane narrow enough to break a single
    word, which neither was observed to do. It is recorded because it was the ORIGINAL premise of
    the row this replaced, and that row's replacement called the premise "wrong" — which is true of
    the two-row claim and not of this one.
  - **Fix** — joining without a space would rebuild a mid-word wrap and break every word-boundary
    one, so it is a choice between two wrong answers unless the pane width is known. Leave it until
    a real pane is seen doing it.

- [ ] **tests/integration/ui_gallery.rs:107** · `the gallery needs 78 columns, and now says so`
  - **Half done.** The skill no longer names sizes the harness cannot run: `pmtui-ui-testing` states
    the 78-column floor, keeps only the boundary sizes at or above it (89/90/97/98), and points at
    the manual scratch-pmtui route for anything narrower, which asserts nothing and so renders at
    any size. Measured exactly: 76 columns fails, 78 passes, at either height; 63x24, 64x24, 63x28,
    72x28 and 76x28 all fail, and 78x28, 80x28, 98x28, 100x24 and 100x28 all pass. NOT the
    100-column `KEYBAR_LABELS_W` threshold, which I assumed first and measured false.
  - **THE PRODUCT IS CORRECT**, which is why this is a harness row and not a UI one. The first
    failure is `Restart card action missing`: the test clicks a card chip found by the literal
    `" r  Restart"`, and a narrow card sheds that chip while the keybar still offers `r` key-only.
    The action stays reachable; only the click target goes.
  - **Fix (what is left, and its real scope)** — running below 78 columns is NOT test plumbing. The
    harness drives real keys and asserts the text each surface shows, across about fourteen stages:
    the Restart chip, the Answer / Goal / Directive overlay titles, the `^X^E` composer chip,
    `Switch session`, `NAVIGATION`, `PENDING 4`, `New task` and the rest. Overlay titles go through
    `overlay_title` truncation and keybar chips shed, so each stage needs a DECISION about what the
    correct narrow rendering is, which is the UI review work itself. I conditioned the first stage
    and a second (`goal-multiline`) failed at once; that is how the scope was established. Do not
    start this as a mechanical fix.

- [ ] **tests/integration/job_scheduler.rs:1030** · `flake observed under the full serial suite`
  - **A MECHANISM FOR "a later sweep wrote the escalation over the selection audit" WAS FOUND AND
    CLOSED on 2026-12-23, and this row is NOT ticked on it.** The stub left its drawn dialog frame on
    screen for the five seconds it slept after writing the selection, and `sweep_until` ticks BEFORE
    it checks `done()` — so a tick landing in that window re-read a pane still showing a live dialog
    and could escalate over `last_status`, which is this row's exact symptom. The stub now clears and
    prints `submitted` when the selection lands. → `docs/decisions.md`, "a stub that keeps drawing a
    dialog is not a stub".
  - **Why it stays open anyway.** 6 of 6 passes is evidence on an UNLOADED machine, and this row's
    own measurement is that the failure needs load ~20 with a competing agent. So the window being
    closed is not proof the flake is gone; it is one mechanism removed. Tick this only after a full
    ignored run fails to reproduce it UNDER LOAD, which is the condition the row already names.
  - **Claim** — `supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` failed once in a
    full `cargo test --test integration -- --ignored --test-threads=1` run (72 passed, 1 failed,
    870s). The final assertion got `last_status` = "waiting on an interactive prompt in its own
    session: Which test layers should I run? — attach to the session and answer it there" instead
    of the selection audit, so the row had ESCALATED by the time the ledger was read.
  - **Why it survives** — Everything before that assertion passed, including
    `consult_prompt.contains("[5] integration + real tmux")` and `selected_live`: the consult
    happened and the submission landed, and only the ledger's `last_status` disagreed. So a later
    sweep wrote the escalation over the selection audit. I did NOT diagnose which. What I
    established: the test passes in ISOLATION on the same tree in 4.44s, and CI's `real-tmux` job
    runs the identical command and passed on the commit this was measured against — so it is
    order- or load-dependent rather than a plain regression. I checked it against the change in
    flight (the `advise::preflight::segments` acronym boundary could in principle add a hard-floor
    hit, which escalates instead of consulting): the fixture at job_scheduler.rs:890-915 contains
    no marker and no run of two capitals, so that splitter returns identical segments for it.
  - **Then measured again.** A full ignored run on a QUIET machine (load ~7) is **73 passed / 0
    failed in 878s**; the run that failed was at load ~20 with a review agent competing, 71/2 in
    1034s. So load is the leading explanation and the row stays open only as a known
    load-sensitivity, not as a suspected product bug. `autopilot_dial::autopilot_off_stops_the_nudges`
    failed in that same loaded run at `assert!(fx.up)` — pmtui not painting inside a 15s budget —
    and also passes on the quiet machine; its two runs differ in TWO ways (load, and a half-reverted
    tail fix that had restored the slow full-file render), so that one is not attributed at all.
    NOTE the sibling `ui_gallery` row now rules BOTH of those out for ITS failure, which weakens
    load as the explanation here too — same machine, same window, same two confounds. Treat "load"
    as untested for this row rather than likely.
  - **Then measured a third time, and LOAD IS NOW TESTED AND REJECTED on Linux.** A devbox peer ran
    each of the two tests 20 times idle and 20 times under artificial load, 80 runs in all:
    `idle-supervisor 20/20`, `idle-autopilot 20/20`, `load-supervisor 20/20`, `load-autopilot
    20/20`, zero failures. The loaded phase ran under 32 busy loops, with the 1-minute average
    ramping from 10.04 to 32.92 by the end, so it spanned and exceeded the load ~20 of the failing
    laptop run. `stress` is not installed on that host, so the load was 32 `while :; do :; done`
    shells, which is CPU contention only and not I/O or memory pressure.
  - **So the remaining difference is the PLATFORM, not the load.** The failing runs were on macOS
    and every passing run was on Linux. That is the same split the codex `send_keys` stub fixtures
    showed in December, where a startup race failed about two runs in three on one OS and never on
    the other. Treat "load" as REJECTED for these two rows and "macOS timing" as the open
    hypothesis.
  - **AND THEN IT FAILED ON LINUX, which refutes "macOS timing" (2026-12-22).** CI's `real-tmux` job
    runs on ubuntu and failed `autopilot_off_stops_the_nudges_without_killing_the_session` at 76
    passed / 1 failed, on PR #214 — a change to `--cancel`'s `ErrorKind` discrimination plus comments
    and docs, touching no autopilot, no nudge and no key handling. Three things separate this from
    the earlier observations. It is LINUX, where 40 runs (20 idle, 20 under 32 busy loops) had been
    clean. It failed at a DIFFERENT assertion — `turned_on`, "`m` should turn autopilot ON", not
    `fx.up`. And the captured pane carried pmd NUDGE TEXT ("native worker skill is unavailable")
    where the row label `a-loop → Autopilot` was expected, which is agent output competing for the
    same pane rather than pmtui failing to paint at all.
    Attribution checked rather than assumed: the test passes in isolation on that branch in 74s, and
    the docs-only PR #215 passed `real-tmux` on the same `main` base inside the same hour. So the
    change is not implicated, and the open hypothesis is now the 15-second
    `wait_for_pane_text_within` for a label that agent output can push out of the capture — not the
    platform.
  - **That next measurement has now RUN, and it did not reproduce.** Ten consecutive runs of
    `autopilot_off_stops_the_nudges_without_killing_the_session` alone on this Linux devbox, on
    `main` at `fb6d16f` — the same tree CI failed one run of — came back 10/10 PASS. So no pane was
    captured at a failure, and the question the loop was built to answer (did the label never appear,
    or appear and get overwritten?) is STILL OPEN. What the loop does settle is where to look:
    Linux local evidence is now 50 clean runs (20 idle, 20 under 32 busy loops, 10 here) against one
    CI failure, so the difference is CI's environment against a local run, and no longer the platform
    and no longer the load. The one piece of evidence still worth its weight is the CI pane itself —
    pmd nudge text where `a-loop → Autopilot` belonged — and only a failing run yields another.
  - **Fix** — Unknown. "Not worth hunting from Linux" no longer holds, because Linux now reproduces
    it. The older
    suggestion below is kept for the record: looping each test 20 times at IDLE on the laptop. If they fail there, the cause
    is the platform and the row becomes diagnosable; if they pass, the trigger is narrower than
    either load or platform alone. If it ever does fail on an idle machine: find which sweep
    overwrites `last_status` after a successful live selection, and whether the pane re-presents the
    dialog after submission. A 15s paint budget missed is the other thing to time directly rather
    than infer.

## confirmed by dogfooding, unfixed (2026-12-18, conductor integration)

Both found by running a real conductor session against this repo, and both recorded first as a
Follow-ups line in `docs/progress.md`, which is the WRONG place — an independent review had already
caught that same misfiling once (`docs/decisions.md`, 2026-12-17). This file owns a confirmed finding
nobody has fixed.

- [ ] **A far host's child job is visible but NOT integrable.** The seeing half is FIXED by #147
  (`5e7a512`): `pmtui session --jobs` is a new read verb — the one verb on that surface that LISTS a
  job row where every other refuses one — and the fleet poll calls it after a successful listing,
  deliberately NOT from `fetch_document`, so a job never becomes addressable to `message --to`.
  WHAT STILL STANDS: `--jobs` carries no `job_branch` and no `job_commit`, so a far child's commit
  cannot be cherry-picked and `a` on one refuses, naming its host. That is stated as a limit in
  `docs/INTERFACES.md` and in #147's body, not as an omission. Carrying them needs its own reader
  bound (they cross a host, so a write-time bound is not a control) and an apply that runs on the
  FAR host, since the commit is in that host's repository and `a` cherry-picks onto the human's own
  checkout. Do NOT close this row by carrying the two fields without that apply: the row would then
  name a branch the human still cannot use.
- [ ] **A host with pmd but no dashboard dispatches a child into a void.** Only a pmtui dashboard
  takes the spawn-broker lease (`App::take_broker_role`, `src/bin/pmtui/app/spawning.rs`); pmd never
  claims a request. So an Autopilot conductor on a host whose dashboard is closed stages its requests
  and nothing ever launches them — measured: two requests sat unclaimed until a dashboard was
  started. Confirmed independently by the laptop session, which traced the same path.
  THE HONESTY HALF IS DONE (2026-12-20): `spawn --status` now lists a receipt-less request as
  `unclaimed` rather than answering `children: []`, so the gap is VISIBLE instead of silent. What
  remains is the launching half.
  Fix shape: pmd runs the broker when no dashboard holds the lease. NOT SMALL — the broker is a
  non-blocking state machine on the dashboard's event-loop thread (`spawning.rs` module note), so
  this means extracting that machine rather than copying it, and a copy will drift. RULED OUT: a
  remote dashboard driving the far broker over ssh. A remote row's writes belong to its host, and
  that would make a second writer of a registry the laptop does not own.
  - **A SPEC EXISTS (2026-12-21)**: the shape of the host port, the four groups it reduces to, the
    launch-endpoint work that has to come first, and the order —
    `docs/superpowers/specs/2026-12-21-broker-host-port.md`. The human folded the cross-socket
    handover fix into this work, because the first three steps make the launch endpoint explicit
    everywhere, which is the coupling the extraction has to break anyway.
  - **Sized, not started (2026-12-20)** — EASIER THAN THE ROW IMPLIES IN ONE WAY: `SpawnBroker` is
    already a struct holding every piece of the machine's own state (`jobs`, `recovered`, `now_ms`,
    `dirty`, `noted`, `settled`, `lease`, `asked_to_stop`, `harvesting`, the last sweep), and the
    arbitration already exists — `take_broker_role` takes `lease::spawn_broker_lock_path`, keyed on
    the REGISTRY, so "pmd brokers when no dashboard holds the lease" is a mechanism to reuse rather
    than invent.
    HARDER IN TWO: the machine is ~1,900 lines across `spawning.rs` and `spawn_phases.rs` and
    reaches its host through about 45 `App`-method call sites — registry writes that each
    revalidate their row (`update_child`, `wait_for_registry`), tmux (`agent_tmux`, `managed_env`),
    the child's seed (`create::fresh_launch_bytes`), `refresh`, and the status/log surface. And
    `refresh` IS RE-ENTRANT: the `harvesting` flag exists because retiring a row calls `refresh`,
    which calls the harvest again. pmd has no `refresh`, so that re-entrancy has to become explicit
    rather than be copied across.
    FIRST STEP, when someone takes it: define what the machine needs from its host as ONE explicit
    port. That step decides whether the remaining 1,900 lines are mechanical.
    ORDER THIS AFTER the row below. The broker lease is keyed on the registry path ALONE, which is
    exactly the filed bug for two dashboards on one registry with different sockets; pmd taking that
    same lease inherits the same bug class.

## confirmed by review, unfixed (2026-12-18, two dashboards on one registry)

Handed over by the laptop session while it fixed the orphan-receipt sweep, and verified here before
filing rather than taken on its word. Its own sweep is safe in this case; these two are not.

- [ ] **A job outlives the dashboard that staged it, and the NEXT broker probes the wrong socket.**
  `lease::spawn_broker_lock_path` keys the broker lease on the REGISTRY PATH ALONE
  (`src/lease.rs:133-137`) with no socket in it, and each dashboard probes its own `agent_tmux`. A
  probe on the wrong socket does not fail: `tmux has-session` there exits non-zero and
  `TmuxDriver::is_alive` is `Ok(status.success())`, so a RUNNING job reads as `Ok(false)` — "not
  alive" — and there is no error for `unwrap_or` to catch. Measured with two real tmux servers.
  THE MECHANISM IS A HANDOVER, NOT ALTERNATION, and an earlier version of this row had it wrong.
  The lease is a `NonBlockingLockExclusive` FLOCK (`lease.rs:158-170`) held for the dashboard's
  life, and `retire_finished_jobs` runs only inside `is_spawn_broker()`
  (`src/bin/pmtui/app/refresh.rs:120`), so two LIVE dashboards never both broker and never take
  turns. The dashboard singleton is per `(registry, socket)` on purpose, so both dashboards do run
  (`lease.rs:128-131`). The real sequence: A brokers, launches child C on socket S_A, A EXITS, its
  flock releases, B acquires the lease, and B then asks S_B about C — which is still running,
  because nothing kills a project terminal when its dashboard exits.
  TWO CALL SITES, AND THEY ARE NOT EQUALLY BAD. Retirement
  (`src/bin/pmtui/app/spawn_harvest.rs`, `is_alive(...).unwrap_or(true)`) retires a live job's row
  and answers its receipt from whatever it had reported — bad, but the receipt is at least written
  from the job's own report. `stop_cancelled_job` (same file, `is_alive(...).unwrap_or(false)`) is
  WORSE: on a cancel it reads the absent session as "already gone", skips the signal and the kill,
  and writes the `cancelled` receipt for a job that is still running on the other socket. Since a
  job is ANSWERED ONCE and the recorded answer beats anything a later pass reconstructs, the real
  result that job goes on to write is then discarded.
  THE SOCKET HALF IS DONE (2026-12-21): `ReceiptSession` now carries a `socket`, and the harvest
  probes that server when it is not this dashboard's — so a child that survives its dashboard is
  judged by the server that can actually see it. → `docs/decisions.md`, "a receipt records the
  socket its child runs on". WHAT REMAINS is the lease, still keyed on the registry alone, so the
  role still hands over; the handover is now safe rather than prevented. (`state::SessionInfo.socket`
  is still dead code.)
  RULED OUT, MEASURED (2026-12-21, PR #200, closed unmerged): guarding on the `claimed_by` pid, the
  way `answer_orphan_receipts` does. It CANNOT FIRE here, because the role moves only when the
  holder DIES, so at handover that pid is already dead and the guard returns false. It also costs a
  fork+exec per job row per 500 ms frame on the UI thread, and it BREAKS two things — a row skipped
  before `cancel_asked` never reaches `clear_cancel_marker`, so a cancel the parent asked for
  silently never happens; and `kill -0` reads a zombie as LIVE and `pid:0` as live always, each of
  which strands a row for ever. The pid guard is right for `answer_orphan_receipts`, which iterates
  receipts under a SHARED project root where another registry's live dashboard really is a
  concurrent writer; it is wrong for this sweep, which iterates one registry's own rows.

## confirmed by measurement, unfixed (2026-12-19, the fleet suite's own fixtures)

- [ ] **`remote::tests::fleet` goes red under load because its fake `ssh` hits ETXTBSY, not because
  anything in the product is wrong.** Measured on the devbox: `cargo test` fails 3 of these, and
  `cargo test remote::tests::fleet` alone still failed 1, with
  `it says what happened, not 'unreadable listing': ssh: Text file busy (os error 26)`
  (`src/remote/tests/fleet.rs:884`). The fixtures write a `#!/bin/sh` stub and then exec it, at
  six-plus near-identical call sites (307, 359, 820, 1436, 1638, 1672, 1707). A sibling test
  thread's `fork` inherits the still-open write fd in the window before its `exec`, which is
  exactly `ETXTBSY` at the stub's own exec. No ordering inside one test can close it, because the
  racing fd belongs to another thread. The victim is RANDOM: three runs picked
  `an_oversized_listing_is_an_error_rather_than_an_empty_fleet`,
  `only_a_zero_exit_from_the_far_tmux_is_an_answer_about_panes` and
  `a_read_inside_its_deadline_answers`, and one full run was clean.
  WRITE-THEN-`rename` DOES NOT FIX THIS, and an earlier version of this row said it did. `rename`
  does not change the inode, and the inherited fd refers to the inode, not the path — so the exec of
  the renamed path still sees a file open for writing. What would work: retry the exec on `ETXTBSY`
  (wrong here, because the exec is in PRODUCTION `remote::fetch`, and production must not carry a
  retry for a test artifact), or create each stub ONCE per process rather than per test, which
  shrinks the window without closing it. There may be no clean fix short of not exec'ing a
  just-written file, so weigh `#[serial]` on this module against the lost parallelism.
  This is a TEST-FIXTURE defect only: production never execs a file it just wrote. It is worth
  fixing because a suite that is red at random on a clean tree trains everyone to read `cargo test`
  as "the usual fleet failures" and to miss a real one.

## confirmed by peer review, unfixed (2026-12-19, the real-codex gate cannot prove an absence)

- [ ] **`a_real_codex_turn_writes_its_conversation_id` bounds the title turn, it does not observe
  it.** The gate waits up to `SETTLE` (45s) for a second turn byte and asserts `turns == Some(1)`.
  Demonstrated false green: with the guard disabled and its title arm delayed 60s behind a marker,
  the marker appeared — the title really fired — and the gate PASSED in 50.67s. A run that generates
  no title at all passes for the same reason, and a hook that wrote a foreign id WITHOUT a second
  byte would pass too, because the id assertion reads the FIRST id to appear and never rechecks the
  final sink.
  The fix the review proposed: instrument the gate's own launch to record each raw notification
  after the generated hook runs, identify the real event by the prompt the gate itself sent, wait for
  both distinct notifications, then assert the final sink equals the real thread's id and the count
  is one — so a timeout reports MISSING EVIDENCE instead of passing. The cost is that the gate then
  runs a wrapped hook rather than exactly the production argv, which is the property that makes this
  gate worth having, so the wrapper must add to the real hook and never replace it.
  Not a product defect. It is a gate that grades more leniently than its own comment once claimed,
  and the deterministic cover meanwhile is the unit test firing codex's captured title bytes.

## confirmed by peer review, unfixed (2026-12-20, sequential escalation past the batch)

- [ ] **The `advice_queue` path still surfaces siblings one at a time, and the worker procedure
  cannot reach it.** For a mixed-policy report, human-owned stops park FIRST while ordinary siblings
  wait in `advice_queue`. Once the human answers, `src/job_engine/stops.rs:170` schedules a decider
  review WITHOUT waking the worker, so a sibling can escalate to the human afterwards as its own
  park. Telling the worker to batch its decisions does nothing here, because the split happens after
  the report is accepted. Deciding this means choosing whether an ordinary sibling waits for the
  human's batch to close, which is a sequencing change in the decider path.
- [ ] **A multi-stop escalation's later questions are not in the decider's situation, and the obvious
  fixes are all wrong.** `project_situation` quotes `DecisionRecord.summary`, which is the FIRST
  question only. Do NOT "just render the rest": `asked` holds fingerprints, and storing the text
  there would bypass the 2,000-character history detail cap. Do NOT add a bare sibling count either —
  that was built and reverted, because a review measured it pushing a real context line out of the
  2,048-byte situation budget for no demonstrated verdict benefit. Do NOT join the per-stop decider
  runs (which DO carry question and options, capped) back to a `DecisionRecord`: there is no stable
  `stop_id` join, `seq` is the consult sequence, and timestamps are not unique.
  What is left, IF a decider need is ever demonstrated: a combined display excerpt built at WRITE
  time from the escalation actually retained, sharing one fixed per-record text budget, with the
  identity fingerprints kept separate. Nobody has shown that need yet.

## rejected by the skeptic (5) — do not re-derive

- **None** — Cargo.toml has no [profile.release], so every shipped binary is built with lto=false, codegen-units=16 and no symbol stripping — users download binaries carrying "full debug symbols".
- **None** — Cargo.toml has no [lints] table, so warning denial lives only in the AGENTS verification command and unexpected_cfgs is never declared.
- **None** — The unclamped cadence compounds into integer overflow: `now + cadence_s as i64` at nudge.rs:177, stops.rs:280, dialog_advice.rs:322 and job.rs:511 panics in debug or wraps in release for a cadence near i64::MAX, and a value near u64::MAX truncates negative so `until` lands in the past and every 500ms sweep re-enters the drive path.
- **None** — Fix the unparseable-token ack loop by filtering `reply.refusal().is_some()` inside `message_cli::run_outbox`.
- **None** — pmd's HELP promises that usage errors exit 2, so the main parser's exit 1 for a missing value breaks a stated contract.
