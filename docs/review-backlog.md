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

## `d` still waits while a scheduled job runs, because the lease is held for a process life (1)

- [ ] **Named by `pmtui-codex` 2026-12-30**, confirmed from `src/bin/pmtui/app/spawning.rs:94` and
  `src/bin/pmtui/session_ops.rs:1169`. The spawn-broker lease is taken on the first frame it is
  free and HELD FOR THE PROCESS LIFE, so a `--drain` broker harvesting an hour-long job blocks a
  dashboard opened meanwhile: that dashboard is not the broker, and `d` on the job row is refused.
  Draining frees the IDLE case only, which is half of what the owner asked for.
  **Fix:** a cooperative hand-over, and codex named its constraints. It needs a REGISTRY-scoped
  signal, because `src/bin/pmtui/takeover.rs:223,255` is socket-scoped. The drain must finish the
  current synchronous frame or harvest and then exit to release; the dashboard must actually
  ACQUIRE before it acts. It must never be signal-killed, and must never drop the lease inside a
  harvest or between `Attempted` and the launch. Codex ran a live two-process control: a job
  reached `Ready`, the holder was stopped between frames, the standby wrote `Done` and retired the
  row with exactly one launch — which proves hand-over for a long-running job, not for every phase.

## a scheduled job sometimes gets no worktree in CI, and nothing says why (1)

- [ ] **Measured in CI 2026-12-30.** `scheduler_server::a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout`
  failed on `main` at `6f2b88e` with `row.launch.branch == None` — the job ran in the project
  directory instead of its own checkout. 80 passed, 1 failed. RE-RUNNING THE SAME COMMIT PASSED, and
  the devbox passes 82 of 82, so it is intermittent and CI-only. It is not a regression from the
  commit it failed on: #246 touches no worktree code and nothing this test exercises.
  The test has since been changed to print `row.launch` and the job log on this failure, because
  `src/bin/pmtui/app/spawn_phases.rs:482` RECORDS the reason — either a `git worktree add` that
  failed or a worktree it could not record — and a bare `expect` threw it away.
  **Fix:** wait for the next occurrence and read the reason it now prints. The two causes need
  different fixes. The "could not be recorded" branch is a registry write, which is the kind of
  thing that fails under filesystem contention on a shared runner and not on a devbox — a
  hypothesis, not a finding. CI git is 2.56.1 and the devbox's is 2.50.1, which is worth checking
  against `git worktree add -b` before anything else is blamed.

## a scheduled-CLI lease test fails about 1 run in 19, but only under the whole suite (1)

- [ ] **Measured 2026-12-30.** `schedule_cli::tests::a_held_write_lease_asks_again_and_writes_nothing`
  panicked at `src/bin/pmtui/tests/schedule_cli.rs:687` once in 19 whole-suite runs, and 0 times in
  40 runs of the `schedule_cli` group alone. So it is load-dependent and not a fault in that test's
  own logic. It predates the drain work and nothing in that change touches it.
  The panic message is `called Option::unwrap() on a None value`, so `try_acquire` answered
  `Ok(None)`: ANOTHER OPEN FILE DESCRIPTION HOLDS THE FLOCK. It is not descriptor exhaustion —
  `ulimit -n` on the devbox is 524288 — and it is not a shared path, because `fixture()` puts the
  registry in its own `tempfile::tempdir()`.
  **Fix:** find the leaked `ProjectLease`. Within one process an `flock` conflicts across two fds
  of the same file, and a deleted lock file's inode can be reused by a later tempdir once every fd
  on it closes — so a lease leaked by ANY test in the suite can block a later test that has every
  right to its own lock. Look for a `ProjectLease` kept alive past its scope, or stored in a
  structure a test leaks, before changing this test. Making the test retry would hide the leak.

## `$EDITOR` with arguments launches nothing, in all five hand-offs (1)

- [ ] **Measured on the real dashboard 2026-12-30** by `pmtui-codex`, reviewing `6b19287`. All
  three physical launchers call `Command::new(editor).arg(tmp)` (`src/bin/pmtui/session.rs` around
  618, 665 and 713), so the whole variable is the PROGRAM NAME. `VISUAL="true --wait"` returned
  `task editor failed: could not launch editor "true --wait"` and kept the seed — the same for a
  bare directory and a missing program, which are correct outcomes. `EDITOR="code --wait"` and
  `EDITOR="subl -w"` are ordinary settings, and both are dead here.
  **Fix:** needs a decision, not a patch. Splitting on spaces breaks a path with a space in it;
  `sh -c` hands the human's variable to a shell, which is a different trust question; `shell-words`
  is a new dependency. Whichever is chosen applies to brief, goal, directive, send and the
  scheduled task together. Pre-existing — it is not a regression from the scheduled-task hand-off.

## a scheduled job's row never leaves, on a machine with nothing else on the agent server (1)

- [ ] **BLOCKER, measured on a second machine 2026-12-29.** A finished scheduled job keeps its row
  for ever. `finish_job_row` takes the keep-the-row branch when `Attested::may_prune()` is false
  (`src/bin/pmtui/app/spawn_harvest.rs` around 962-997, `src/bin/pmtui/app/spawning.rs:218`), and
  `d` refuses the same row. The far machine ran two jobs at the same moment, same task, separate
  registries and private sockets, with ONE variable: whether another tmux session lived on the
  agent server. Alone, receipt `done` at 09:34:18, server gone at the same moment, and the row
  survived 240 seconds of one-second polling with the dashboard open. With one extra `sleep 900`
  session, the row retired inside the same poll. A spawned child normally has its PARENT'S terminal
  on that server, so the server outlives it and answers; a scheduled task has no parent, so on a
  machine whose fleet is scheduled tasks alone the server exits with the job and nothing ever
  answers. **Fix under review:** a proven process exit (`job.done`, which
  `job_wrapper_finished` already accepts to finalize an outcome) authorises RETIREMENT, while
  attestation stays required to KILL. `may_prune` carries no rationale of its own, but the
  neighbouring evidence is real and is `pmtui-codex`'s, so it is being asked first. Rejected
  without evidence: widening `may_prune` outright.

## the scheduler across hosts: what is not built, and what cannot be told apart (2)

- [x] **Tab `3` is local-only and does not say so.** FIXED: the list now covers this machine and
  every configured host, the title names the scope, and each row carries its owner. My framing of
  this row was wrong — the header's counts were already fleet-wide and the LIST was the
  single-machine half. → `docs/decisions.md`, "the Scheduler tab names the machines it covers, and
  the list was the liar" (2026-12-29).
- [ ] **A delegated schedule write blocks the dashboard.** It runs inline, so a keypress aimed at a
  slow host stalls the UI for up to ssh's `ConnectTimeout`. Every delegated verb already pays this;
  `Space` on the Scheduler tab now pays it too, and `Space` feels like a local toggle. **Fix:** move
  delegated writes off the render thread, which is a change to every delegated verb and not just
  this one.
- [ ] **A far schedule changed by somebody else does not appear while you watch it.** The far list is
  read once per tab-open plus once after each delegated write, matching the local cache's shortcut.
  **Fix:** fold the schedule read into the 2s fleet poll. Weigh it: that is a third ssh round trip
  per host per interval.
- [ ] **Two builds cannot name themselves in a skew test.** `Cargo.toml` is 0.4.12 and the scheduler
  did not bump it, so the merged scheduler and the released build both print `pmtui 0.4.12`. A far
  host older than `pmtui schedule` answers that word with exit 2, which a bad argument also answers.
  A caller can tell them apart today only by reading the `command` field in the `--json` document,
  which every document carries for this reason. **Fix:** a release bumps it, which is this project's
  convention (a bump is its own `Release vX.Y.Z` commit touching `Cargo.toml` and `Cargo.lock`
  alone). Rejected: a `build.rs` stamping the commit, which adds a build-time git dependency to a
  public project and would print differently from a tarball build. Asked for by the far machine,
  which needs it before ssh-drop, slow-host and skew tests can name their two sides.

## scheduled tasks: what a job is NOT checked against (3)

Found while closing `pmtui-codex`'s review of the folder scheduler, 2026-12-29. A scheduled job is
checked against the one entry that asked for it, by id, when it is staged and again before launch
(`src/bin/pmtui/app/spawning.rs`, `schedule_refusal`). Three things are still outside that check.
None is a security boundary: a same-user job can write `schedules.json`, so this is defence in depth.
→ `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".

- [ ] **A retimed entry still launches.** The request does not carry the time it was fired for, so
  changing an entry's time after staging does not stop the staged job. **Fix:** record the fired-for
  `at_sod` on the request and compare it. Weigh first: a human who retimes a task mid-flight may well
  want today's already-started run to finish.
- [ ] **The task text is not compared.** Neither are agent, model and title. A forged request for an
  authorised folder chooses them freely. **Fix:** compare the Message with the entry's `task`. The
  cost is real: editing the task between firing and launch would then lose that day's run, and
  "a save is not live revocation" is the settled rule for exactly that window.
- [ ] **A destination directory replaced by an empty readable one still retires the row.** The
  unreadable case is fixed and keeps the row; a directory recreated after a move, or an empty mount
  point, still reads as "nobody to answer". **Fix:** a provenance marker on the row, which reaches
  `spawn_phases.rs` and `registry.rs`.

## found by inspection, not reproduced (2) — the spawn-broker lock's edges

Both found by `pmtui-codex` on 2026-12-29, reviewing "a job is removed under the broker lease,
whoever asked" (`docs/decisions.md`, 2026-12-29). It states it did NOT reproduce either one, and
that neither defeats the ordinary same-path test for an extant job row. Recorded rather than fixed
because each widens the lock's scope, and that is a design question.

- [ ] **A symlink alias to the registry is a second lock.** The broker lock path is derived from the
  registry's SPELLING (`src/lease.rs:133`), `session_cli.rs:571` returns that spelling verbatim, and
  `Registry::load` follows file symlinks. So two processes naming the same registry through
  different paths each take their own lock and both broker. **Fix:** canonicalise the registry path
  before deriving the lock, or refuse a registry argument that is a symlink. Weigh against the
  blast radius: every lock path in the product is derived this way, not only this one.
- [ ] **`remove` decides whether it needs the lease from its pre-lock snapshot.**
  `src/bin/pmtui/session_ops.rs:1155-1167` reads the registry, then takes the lease only when THAT
  read saw a job. A row absent or not-a-job at that read, reused as a job before the kill, reaches
  the rowless or unbound kill path without a lease; the launch is revalidated later, at `:1346`,
  under `drop_row`'s registry lease. **Fix:** re-read under the lease and refuse on disagreement.
  Not: take the lease for every removal — that would refuse an ordinary session's `d` whenever a
  broker runs, which is the cost the decision entry already rejected.

## observed, not yet diagnosed (4)

- [ ] **`.github/workflows/release.yml`** · `build darwin/arm64 is not allocated a runner, and a
  release needs two or three manual reruns`
  - **Claim** — v0.4.11 concluded FAILURE twice before publishing. Each time `build darwin/arm64`
    was CANCELLED, which skips `release`, so three green tarballs shipped nothing. v0.4.10 needed one
    rerun for the same job. Two releases in a row have now required manual intervention.
  - **Measured signature, which separates it from the case this file already documents** —
    `steps=0`, but `startedAt` 18:41:15 and `completedAt` 18:56:15: it waited FIFTEEN MINUTES and
    was then cancelled with no runner. The comment at `release.yml:139-147` records a DIFFERENT
    class — an unsupported runner label cancels INSTANTLY, `started_at == completed_at`, and reruns
    do not clear it. A rerun does clear this one, which is the v0.1.17 artifact-timeout behaviour.
    Read the timestamps before choosing: the two look identical in `gh pr checks` and the remedy
    differs.
  - **CONFIRMED BY GITHUB'S OWN ANNOTATIONS, which the API does not expose** — the human read these
    in the web UI, which is where `release.yml:148-151` says this class is legible and nowhere else:
    - `build darwin/arm64`: "The job was not acquired by Runner of type hosted even after multiple
      attempts" — GitHub's allocator giving up, which is what the 15-minute wait with `steps=0` is.
    - `build darwin/arm64`: "Due to capacity constraints, jobs targeting macOS arm64 runners may
      experience longer queue times." GitHub NAMES the cause. So a rerun is a lottery against
      capacity rather than a remedy, and it wins only if the queue happens to clear inside the
      allocator's own retry budget.
    - `release`: "Internal server error. Correlation ID: 9324e8de-ac56-457d-9803-f3cf6501c44a" — so
      on at least one attempt `release` did not merely skip, it failed on GitHub's side. That is a
      SECOND failure mode in the same run and must not be conflated with the skip.
  - **THE TIMINGS, AND THE THEORY THEY REFUTED** — five attempts on the same label, and the fifth
    published:

    | attempt | queued | outcome |
    |---|---|---|
    | v0.4.10 arm64 | 06:53:49Z | **success**, runner in <5s, built in 90s |
    | v0.4.11 arm64 | 18:41:15Z | cancelled at 15:00, `steps=0` |
    | v0.4.11 arm64 | 19:13:31Z | cancelled at 15:00, `steps=0` |
    | v0.4.11 arm64 | 20:35:29Z | cancelled at 15:01, `steps=0` |
    | v0.4.11 arm64 | 21:19:19Z | **success**, built in 94s, AT PEAK |

    I read the first four as a time-of-day window and wrote "retry between 06:00Z and 07:00Z; at
    peak the odds are zero" into this row. THE NEXT ATTEMPT REFUTED IT: 21:19Z is peak and it
    allocated immediately. Four failures and one off-peak success looked like a schedule and were
    not one.
    AND THE REPLACEMENT CLAIM WAS ALSO TOO STRONG, on `pmtui-codex`'s reading: five samples do not
    establish fifteen minutes as a documented allocator guarantee, and "a retry eventually wins" is
    a promise this row cannot make — v0.4.11 took seven attempts and that is a count, not a bound.
    What the samples show is that allocation is INTERMITTENT and unavailability is EXTERNAL. Treat
    this as a release availability RISK, not as a procedure with known odds.
    #235's artifact pins do not touch this: they change steps that run AFTER allocation
    (`release.yml:155,219,227`), and a leg that never receives a runner never reaches them.
  - **The asymmetry is the lead** — `macos-15-intel` allocated and built in under five minutes on the
    same run where `macos-15` arm64 got nothing, twice. So this is arm64 capacity for that image
    generation, not the workflow's own configuration. The pairing is deliberate and documented: both
    darwin assets must come from one macOS generation, so floating ONE label is not available as a
    fix. → `release.yml:132-154`.
  - **Fix shape, none of it verified** — raise the job's queue tolerance if GitHub exposes one;
    or move BOTH darwin legs to a generation with arm64 capacity, which needs checking what Intel
    images still exist, since Intel macOS runners are themselves being retired; or publish the
    release from the assets that did build and attach darwin/arm64 when it lands, which changes what
    a release means and should not be done to dodge a queue.
  - **Do NOT close this by making `release` run when a build was cancelled.** A release missing one
    platform's tarball would publish silently, and `install.sh` resolves the latest version for every
    platform.

- [ ] **`src/worker/tests/turn_end_hooks.rs:104` · `the_version_probe_reads_stdout_and_gives_up_on_failure_or_a_hang`** ·
  `flaked once under full-suite load, and the failing assertion was not captured`
  - **Claim** — this test failed once in `cargo test` on 2026-12-23 while a `cargo-llvm-cov` run was
    being torn down on the same machine, then passed in isolation and on an immediate re-run of the
    full suite. The change in the tree touched `drive.rs`, `doctor/checks.rs` and `keys.rs`, none of
    which this test reaches, so a real regression is not a candidate. It has four timed assertions
    and three of them share the SHORT 300 ms bound, including the absent-binary case at `:122` —
    which the comment at `:112-113` says uses the generous bound ("only the hang case uses the short
    bound"), so the comment and the code already disagree.
  - **HALF OF THIS ROW IS STALE (2026-12-23)** — the comment/code disagreement it describes is
    FIXED. The bounds are now named for what a timeout would MEAN at each assertion: `ok` and
    `fails` use 120s, `hangs` uses 300ms, and `absent` returns at `spawn` without consuming a bound
    at all (`turn_end_hooks.rs:130-149`). → `docs/progress.md`, "the two smallest real items".
  - **What is missing, and is ALL that is left** — WHICH assertion failed. The run was filtered to
    `^test result` lines, so the panic message was lost. Do not guess at the mechanism from the
    bound alone. This is the ONLY row here whose panic was never captured.
  - **Fix** — unknown until it is seen again. Next occurrence, capture the panic; a flake that fails
    CI costs a whole run, and `release.yml` gates on CI's `verify` for the tagged commit.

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
  - **RECLASSIFIED (2026-12-23) as a diagnosed retention limitation, not an undiagnosed defect**, by
    `pmtui-codex` reading the current tree. Three corrections to this row's own text:
    - `Liveness::Gone` IS OBSOLETE. The prune gates on `Attested::may_prune`, which is only
      `ThisLaunchIsGone` (`app/spawning.rs:217`), reached through `verdict.may_prune()`
      (`app/spawn_harvest.rs:186,189`). Read those, not a type that no longer exists.
    - THIS ROW'S SECOND SUGGESTED FIX IS REFUTED. The orphan sweep takes `Ready` receipts ONLY and
      excludes rows still listed (`app/spawn_harvest.rs:219-230`), so it cannot reach a listed row,
      and a FINAL receipt supplies no death evidence in any case — that is the two-authorities rule,
      not an accident of the sweep.
    - `d` DOES NOT CLEAR IT EITHER, which this row implied it did: a silent identity-bearing launch
      is refused (`session_ops.rs:1023-1042`), and `--launched-on` supplies only a missing ADDRESS,
      never a missing server ANSWER (`:974`).
  - **Fix** — independent evidence that a server ENDED, which is not a reread of its socket; or an
    explicitly CHOSEN retention policy for a row nothing can place. Keep the two authorities.
    → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".

- [ ] **tests/integration/job_scheduler.rs** · `flake observed under the full serial suite, WITH its
  failing assertion captured`
  - **THIS ROW DOES HAVE ITS EVIDENCE (noted 2026-12-23)**, unlike the `turn_end_hooks` row above,
    and I repeatedly described both as uncaptured. The failed `last_status` is recorded below. Two
    further corrections from `pmtui-codex`: this row BUNDLES a second, different `autopilot_dial`
    failure that deserves separating, and its load/macOS/late-pane explanation is a HYPOTHESIS
    stated as fact — the stub clears at `job_scheduler.rs:936`, and the CI evidence never
    established that nudge text displaced the label (`docs/decisions.md:1288-1293`; the current dial
    capture is `autopilot_dial.rs:555,630`). Keep the symptom and the evidence; drop the diagnosis.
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

## confirmed by measurement, unfixed (2026-12-19, the fleet suite's own fixtures)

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

## accepted bounds (1) — recorded, not open defects

A finding whose blast radius was traced and journaled, kept so nobody re-derives it as a bug. It is
NOT in the open list because there is nothing to decide: the bound is the answer.

- **`src/tmux/real.rs`** · `the done-signal is written by the process whose death it attests`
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
  - **THE BOUND IS TRACED AND THE ROW STAYS RECORDED (2026-12-23), decided against fixing it by a
    layout migration.** `Attested::may_prune` is `matches!(self, Attested::ThisLaunchIsGone)`
    (`app/spawning.rs:217`), and the harvest passes it straight into the destructive step as
    `self.finish_job_row(&row, &endpoint, verdict.may_prune())` (`app/spawn_harvest.rs:189`). That
    verdict comes from the server-identity attestation, NOT from the done-signal, so a forged signal
    publishes a WRONG ANSWER and cannot delete a checkout; uncommitted work is out of reach of this
    defect. The proper fix moves per-step artifacts into a dashboard-owned runtime dir
    (`remote::host::control_dir` is the precedent), touching `ProjectPaths`, `spawn_step`, the
    harvest and every layout test — a large change whose payoff that bound limits.
    → `docs/decisions.md`, "a forged done-signal can lie, and still cannot delete".
  - **The `{done}.code` note is ANSWERED and carries nothing** (checked 2026-12-22, read not run).
    `spawn_step` does clear only `{done}` (`real.rs:527`), but the wrapper's own
    `echo $? >{done}.code` TRUNCATES, and it always runs: it is `;`-separated after `{cmd}`, so even
    a command the shell cannot find reaches it with 127. So a stale `.code` is overwritten before
    `code=$(cat {done}.code)` reads it one line later, and `rm -f` clears it after. The same holds
    for `{done}.tmp`, which `printf >` truncates before `mv -f`. The only way to skip the write is
    the shell dying mid-group, and then the read does not happen either. Nothing to fix; the rest of
    this row — that the signal lives where the job's own agent can write it — still stands.


## dropped by the owner (1) — do not re-derive

- **A host with pmd but no dashboard dispatches a child into a void.** Dropped 2026-12-23 on the
  owner's answer: "I do not need spawn work to run with no dashboard open." The row was CONFIRMED,
  not refuted — two requests did sit unclaimed until a dashboard started, and `spawn --status` still
  reports them `unclaimed` rather than silently, which is the honesty half and stays. What was never
  settled is the product question the spec itself raises first: whether pmd stays incumbent, yields
  to a returning dashboard, or brokers only on opt-in. The owner answered it by removing the need.
  Do not reopen this from the code: the broker's ~1,900 lines and its 45 `App` call sites are an
  accurate sizing of a port nobody wants. Reopen it only if the owner asks for unattended dispatch.
  → `docs/decisions.md`, "the broker port is work nobody needed";
  `docs/superpowers/specs/2026-12-21-broker-host-port.md`.

## rejected by the skeptic (5) — do not re-derive

- **None** — Cargo.toml has no [profile.release], so every shipped binary is built with lto=false, codegen-units=16 and no symbol stripping — users download binaries carrying "full debug symbols".
- **None** — Cargo.toml has no [lints] table, so warning denial lives only in the AGENTS verification command and unexpected_cfgs is never declared.
- **None** — The unclamped cadence compounds into integer overflow: `now + cadence_s as i64` at nudge.rs:177, stops.rs:280, dialog_advice.rs:322 and job.rs:511 panics in debug or wraps in release for a cadence near i64::MAX, and a value near u64::MAX truncates negative so `until` lands in the past and every 500ms sweep re-enters the drive path.
- **None** — Fix the unparseable-token ack loop by filtering `reply.refusal().is_some()` inside `message_cli::run_outbox`.
- **None** — pmd's HELP promises that usage errors exit 2, so the main parser's exit 1 for a missing value breaks a stated contract.
