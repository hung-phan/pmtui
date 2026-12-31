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

## a refused tier write can still have moved the dial (1)

- [ ] **`session --tier autopilot` writes `config.json` BEFORE the resume that can fail, so exit 3
  `changed:false` can leave the dial set and the row still paused.** `session_ops.rs` writes
  `cfg.autonomy` and then calls `set_enabled(reg_path, id, true)?` — and the `?` is the problem: a
  contended registry lease fails there, after the dial is already on disk.

  **MEASURED 2026-12-31** by `pmtui-codex` on a real scratch registry: it paused `alpha`, saved its
  goal, held `registry.json.write.lock`, and invoked `session --tier autopilot`. The answer was exit
  3, `busy`, `changed:false` — and `config.json` said autopilot while the registry still said
  `enabled:false`. A row in exactly that state is one `Daemon` sweep returns on before it reads the
  tier, so nothing drives it and nothing says so.

  **Found because a status lied about it.** The dispatched goal-then-tier path said "autopilot is NOT
  on" for a refused dial, which the exit code cannot support. That WORDING is fixed — every refused or
  unknown dial now says "the autopilot change did not complete … read the row" — but the partial write
  itself is untouched and pre-existing.

  **Fix:** make the pair atomic under the registry write lease, or write the dial only AFTER the
  resume succeeds. The second is smaller and keeps the one-direction rule ("turning autopilot off must
  not resume a paused row"), but it reorders a file write that `Daemon` reads, so it wants its own
  test. Do not fix it inside a dispatch change.

## a guarded verb needs a row-instance token, and the derivable fields cannot supply one (2)

- [ ] **`session --message` and `session --remove` carry only a row id, so a row recreated between
  the human's intent and the execution receives the message or the kill.** The side that acts
  resolves the row when the command runs, and every later check is against the row as it then stands.

  **THE WINDOW IS `d` -> `y`, NOT THE DISPATCH.** I argued the guard could cover a DELEGATED remove
  alone, on the reasoning that the gap needs a far host and an ssh round trip. **MEASURED 2026-12-31**
  by `pmtui-codex` at `814659a` with NO ssh and NO async dispatch: open the real delete confirmation
  on a local Standard row, independently remove it and create a replacement at the same root and id,
  then press `y` through `handle_key`. Status said `removed alpha`; the REPLACEMENT's driver recorded
  the termination, its state directory was gone, and the board held zero rows. Production create,
  registry, state and remove code; only tmux was faked. So a local-only exemption accepts a measured
  loss — it is not the absence of a window.

  **MEASURED 2026-12-31** by `pmtui-codex`, with production create/remove and registry and a fake
  tmux: `create(Standard) -> remove -> create(Standard, a different assignment)` in the SAME folder
  produced two rows with EXACTLY the same `(id, root, session, conversation_id)` —
  `(alpha, same root, pm-alpha-447f6d19, None)`.

  **So comparing the derivable fields cannot work, and this is not a matter of thoroughness.**
  `tmux::session_name` is a pure function of `(id, root)` (`src/tmux/session_names.rs`), so a
  replacement at the same id and root gets the IDENTICAL terminal name. Ordinary create sets
  `conversation_id: None` (`create_core.rs`), so comparing it distinguishes nothing — and refusing
  two `None`s would refuse every genuine fresh row. An `--expect-root` guard is worth having as an
  incremental fix for the MESSAGE case, which is the hole that was measured first; it is not the
  identity guarantee for a guarded remove.

  **The fix is one opaque ROW-INSTANCE TOKEN**, minted at registration, stable across rename and
  restart, FRESH on re-create and fork, exposed in the listing, and accepted as `--expect-instance`
  on the guarded verbs only. Specified by `pmtui-codex`.

- [ ] **The token lives on `ProjectEntry`, and it is an equality precondition — NOT a credential.**
  An optional `instance_id`, persisted in the SAME write that registers each new row: ordinary
  create, fork, and broker staging.

  I had asked whether it should hide somewhere a human cannot edit, on the reasoning that a token a
  person can copy is one the far side cannot trust. `pmtui-codex` corrected the classification: it
  guards against a STALE REQUEST, not against a forger. Moving it into pmd-owned state buys nothing
  against the same OS user, and would make an ordinary Standard row depend on an optional pmd. A
  human who deletes the field makes old confirmations FAIL CLOSED, which is the safe direction;
  copying or restoring a complete old identity is outside the guarantee and should be stated as such.

- [ ] **Existing rows get tokens from an explicit, idempotent MIGRATION — never from a read.**
  Runnable headless against a named registry, and a write-capable dashboard startup invokes the same
  operation for its own. The installer does not know every registry, and a remote-only host may never
  open a dashboard at all.

  Under an ACTUALLY held lease (`WriteLease::is_locked`, `src/registry.rs`), reload the current rows,
  assign fresh ids ONLY to missing entries, save together, and preserve every existing id. **No mint
  in deserialize, in `--list`, or in evaluating the guard** — which answers the objection that made me
  ask: minting on first read would be pmtui writing to a row during a READ.

  A tokenless listing or an already-open confirmation cannot inherit a token. The sequence is:
  migrate on the host, refresh, reopen, confirm. Guarded actions stay refused until then; unrelated
  reads keep working.

- [ ] **A refusal says WHICH fact refused it, and NEVER discards the human's draft.** I proposed two
  refusals — absent and mismatched — and described the absent one as "this row predates the guard".
  `pmtui-codex` corrected both halves: a missing id does NOT establish age, because an older writer
  erases one (the same measurement as the row below), and a mismatch establishes that the recorded id
  CHANGED, not why. Four distinct cases, checked in this order — **row absence first, then the
  CURRENT row's token, then the mismatch**, so two missing tokens never read as a replacement:

  1. no row at that address: "The session is no longer listed."
  2. the current row has no id: "This session has no instance ID. Complete the registry migration,
     then reopen the confirmation."
  3. the row has one and the confirmation does not: "This confirmation was opened without an instance
     ID. Reopen it to review the current session." — no migration needed.
  4. both present and different: "The session identity changed since you opened this confirmation.
     Review the current row before removing it."

  All four say that this action removed nothing, and none of them routes to the rowless cleanup path.

  **The draft survives every one of them.** `lifecycle.rs`'s `Err` arm calls `message_drafts.remove`
  unconditionally today, which is right for a row that is genuinely gone and wrong for a refusal:
  a missing or mismatched identity is no authority to throw away typed text. Keep the
  row-vanished policy separate from the refused action, and never seed the REPLACEMENT's composer
  from the old `(host, id)` draft or send it there.

- [ ] **An OLD registry writer erases the field, so migration cannot be a once-per-version stamp.**
  **MEASURED 2026-12-31** by `pmtui-codex` against the INSTALLED v0.5.0: `session --rename` exited 0
  on a scratch row and dropped a seeded `instance_id` on save. That is a statement about builds that
  predate the field rather than a defect in current code — but it is the deployment constraint:

  - every active registry WRITER must be upgraded, not only the dashboard;
  - rerunning the migration after an old writer erased ids must mint NEW ones;
  - and a previously captured id then refuses, which is correct.

  **Test:** an old dialog, then migrate, then `y` refuses; a fresh dialog works; a second migration
  preserves every token.

- [ ] **The captured target must come from the CONFIRMATION, not the dispatch — and today's capture
  is not evidence.** `d` opens a confirmation and the human takes however long they take; `y` must
  authorize the target captured when the confirmation OPENED and never substitute the latest
  snapshot. The same holds for `s` at composer open.

  `App::confirm_target` falls back to the bare id when no remote root is known
  (`app/remote_ops.rs`, the `unwrap_or_else(|| id.clone())`), which cannot stand as an identity for a
  guarded verb.

  **Refusal rules, all before any kill, receipt or prune:** a missing row or token, a mismatch, or a
  far version that cannot enforce the guard must REFUSE. Never fall through to the existing rowless
  cleanup path, and never retry without the guard. Check at the far mutation boundary under
  serialization with row replacement, and keep the tmux attestation
  (`docs/DESIGN.md`, [Lifecycle](DESIGN.md#4-lifecycle)).

  **Acceptance:** hold A's confirmation open, remove and recreate B at the same id and root, then
  confirm — B's pane, state and row all survive. Testable BEFORE the render-thread caller is
  converted, which is the order to do it in.

## a second flaky test, on Linux this time (1)

- [ ] **`src/bin/pmtui/tests/schedule.rs` · `an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success`
  fails intermittently in a FULL run and never alone.** Seen 3 times across roughly a dozen
  all-target runs on the devbox on 2026-12-30, interleaved with runs where it passed; 5/5 passes when
  filtered to itself, and 3 consecutive clean full runs immediately after one failure.

  NOT diagnosed, and NOT the same row `#267` added — that one is
  `broker_headless.rs::a_drain_keeps_running_until_the_request_it_found_is_answered` on macOS. Both
  are drain-adjacent, which may or may not mean anything.

  **Fix:** not known. It first appeared while the write registry was being moved and converted, so
  the first suspicion is shared process-wide state the test does not own — but the registry is
  per-`App`, and three clean runs on the final tree argue against a change having caused it. Capture
  the failing assertion's actual value before theorising; the two failures observed so far printed
  nothing useful because the run was filtered through `tail`.

## an install and a working copy can interleave (1)

- [ ] **Nothing serializes an install against the launcher's daily auto-update.** The generated
  launcher takes `$CACHE/update.lock` around its own update, but `install.sh` run explicitly does
  NOT, and neither does `scripts/link-release.sh --replace-installed` / `--restore-installed`. So a
  background update can interleave with either, writing `$LIBEXEC_DIR` while one of them is moving
  the same two files.

  Raised by `pmtui-codex` alongside the silent downgrade, which IS fixed
  (→ `docs/decisions.md`, "an install invalidates a displaced backup, because only the installer
  knows"). It states plainly that it **did not exercise simultaneous writes**, so this is a reasoned
  hazard and not a measured one.

  **Fix:** have both take the launcher's `update.lock`, with its existing staleness protocol — a pid
  file and an mtime check, so a dead owner cannot wedge it. Worth measuring first: the window is one
  `install_binary` per file, and the auto-update is throttled to once a day, so a reproduction may
  need the timer forced.

## the installed name is not the project name (1)

- [x] **`install.sh`'s `APP` is now `pmtui`, and the legacy name is a compatibility surface.**
  DONE 2026-12-31: the asset is published under both names, `install_prebuilt` asks for both newest
  first, `adopt_legacy_state` carries the version marker into the new state directory, the Updates
  row answers either installer root by existence, and `PMTUI_*` env vars are read with the
  `AGENT_MANAGER_*` ones as fallback. → `docs/decisions.md`, "the installed name becomes the
  project name, in two releases".

- [ ] **The RUNTIME LOCK ROOT and the ssh control directory still say `agent-manager`, and moving
  the first one needs a dual take.** `src/lease.rs` roots `socket_owner_lock_path` at
  `$XDG_RUNTIME_DIR/agent-manager`, and `src/remote/host.rs` puts the ssh ControlMaster sockets
  under the same name.

  **Not a text replace, and not for the reason this row used to give.** The earlier note said the
  DASHBOARD's single-instance lock lives there; it does not — `pmtui_lock_path` and
  `daemon_lock_path` are both relative to the REGISTRY directory, so they are untouched by the app
  name. What lives under the runtime root is `pmd-owner`, the socket-global lock that stops a
  second registry's pmd from reaping and typing into the first registry's sessions on one tmux
  server. A build at a new path cannot see a lock held by a build at the old path, so the move
  itself is the hazard: two pmds, one socket, each reaping the other's rows.

  **Fix:** the release that moves it takes BOTH lock paths for one cycle, then a later one takes
  only the new. The ssh control directory has no such constraint — a moved path just opens a second
  ControlMaster — but it costs an extra connection per host for one cycle, so it moves with the
  lock rather than alone. Deferred deliberately: both names are invisible to a person, and the
  visible rename shipped without them. `docs/GUIDE.md` names the ssh socket paths, so they move
  together.

- [ ] **A later release must drop the legacy asset name, and nothing yet says when.** Publishing
  both forever is the cost of never knowing whether a pre-rename install remains. The release that
  drops it needs a reason to believe none does; until then the extra tarball is the price.

## a remote send names a row, not a terminal (1)

- [ ] **`session --message` carries no expected destination, so a row recreated between dispatch and
  execution gets the message.** The wire carries id, registry, socket and the text
  (`app/remote_ops.rs`); the far side derives the pane from the row as it stands when the command
  runs (`session_ops.rs`). **MEASURED 2026-12-30** by `pmtui-codex` with scratch far-side controls:
  with `alpha` absent the send correctly refused ("alpha is gone from the list"); with `alpha`
  recreated under a DIFFERENT root first, the same command reported `Changed` against the
  replacement, whose new fake pane was the only one live. The composer still held the old root.

  PRE-EXISTING in the wire contract, and the submission tag does not touch it: the tag owns which
  COMPOSER an answer may close, on this side. THE WINDOW IS NOT NEWLY LONGER — `pmtui-codex`
  corrected that claim, and it was right: the synchronous predecessor spent the same whole ssh round
  trip in flight. What it could not do was let this dashboard ACT while the send was outstanding. So
  what grows is the set of reachable interleavings: this same dashboard can now navigate away and
  issue a conflicting lifecycle action against the row while a send is out, plus the worker thread's
  own scheduling delay. Neither version could freeze another dashboard or the far registry.

  **Fix:** pass an expected root, or the derived terminal name, and refuse a mismatch on the far
  side — the shape `terminate_bound` and `request_stop_bound` already use for a destructive step
  (`docs/DESIGN.md`, "Lifecycle"). It is a change to the `session` command surface, so it needs a
  `docs/INTERFACES.md` entry, which is why it is not in the dispatch change.

  THERE IS NO SILENT-IGNORE CASE TO DESIGN AROUND. `pmtui-codex` ran a hypothetical `--expect-root`
  against the installed binary: exit 2, `usage_error`, `changed: false`, "unknown argument", from the
  catch-all in `session_cli.rs`. So an older far pmtui REFUSES the guard rather than dropping it. The
  compatibility hazard is therefore a deliberate FALLBACK — retrying with the guard stripped would
  deliver exactly the send the guard exists to prevent. A guard-required send must keep the draft and
  say the far version lacks support.

  A same-id SAME-ROOT replacement still would not be told apart, and needs a stronger identity than a
  path if that matters.

## the scheduler across hosts: what is not built, and what cannot be told apart (4)

- [ ] **A delegated write blocks the dashboard, and the freeze is LOAD-BEARING.** It runs inline, so
  a keypress aimed at a slow host stalls the UI for up to ssh's `ConnectTimeout`. **MEASURED
  2026-12-30** on a far host's laptop: ssh stalled 40 s by a wrapper, and `Esc` took effect 40.2 s
  after `Enter`. A real dead link can be longer, since the keepalive settings decide it.

  NOT a deadline on the write — `run_delegated_read`'s doc has the reason and the far host reached it
  independently: a timeout does not undo the far write, and reporting one as "could not reach"
  invites a duplicate. It is the KEYS that must stop waiting.

  **But the stall is also an in-flight gate**, because a blocked dashboard cannot fire the same verb
  twice. I claimed the surface's own idempotency made that gate cosmetic. `pmtui-codex` REFUTED that
  on 2026-12-30, by call site:
  - `remote_ops.rs:809` is `session --message`: two accepted sends type TWO TURNS.
  - `:946` is session CREATION, not schedule creation, and `create_core.rs:122` reserves a fresh id
    per call — a duplicate makes a second session. Remote `--fork` reserves a fresh id too
    (`fork_core.rs:161`).
  - A repeated `--restart` can stop the REPLACEMENT (`session_ops.rs:473`).
  - `:318` and `:956` are compatibility continuations: they must stay in the SAME operation, fire
    only on an affirmative `usage_error`, and never on an unknown transport outcome.
  - Even schedule create dedupes only WHILE THE ENTRY EXISTS — see the next row.

  Ordering is a second hazard, not a detail: **the far lease orders ARRIVALS, not keypresses.** Two
  edits from one read can commit the FIRST intent and refuse the second as stale, and an old enable
  can arrive after a new disable and turn a task back ON. `submit_remote_goal` also requires
  CONFIRMED goal success before it enables Autopilot (`app/prompts.rs:460-477`), so a queued write
  must never masquerade as `Delegation::Sent`.

  **Fix, as specified by that review:** one operation in flight per captured target, keyed by
  `(ssh target, registry, resource kind, id)` — not per host, because an unbounded stall on row A
  would then block every write to B on that host — with total parallel ssh bounded separately.
  Reject a duplicate submit; refuse a second edit visibly, or queue it only with explicit
  reconciliation. An ssh loss after dispatch is OUTCOME UNKNOWN: release the worker, imply nothing
  about the file, and never auto-retry a non-idempotent verb. `Esc` and navigation may dismiss the
  UI but never the outstanding operation, and a completion must be TAGGED so a late result cannot
  close a newer form or clear a newer draft. Session create has no id yet, so it needs a stable
  pending-submission token held across re-entry, or a conservative per-host create slot.

  This serialises THIS dashboard only; cross-dashboard concurrency still needs far-side
  preconditions. Its prerequisite — a delayed duplicate create resurrecting a deleted task — is
  FIXED. → `docs/decisions.md`, "a deleted task stays deleted, because an entry cannot be its own
  replay record" (2026-12-30).

  **`session --message` OFF THE RENDER THREAD — SPECIFIED (2026-12-30), not written.** Traced by
  `pmtui-codex` at my request, because this path is NOT the scheduler's shape:
  - **`None` MEANS LOCAL.** `deliver` (`app/sending.rs`) falls through to `write_to_pane` on it, so
    a dispatched send answering `Ok(None)` would type a human's prose into the LOCAL pane and call
    it delivered. Split at remote submission; the local write stays synchronous.
  - **`--answer` DOES NOT ride this path**, though the comment at `remote_ops.rs` said so until this
    was written. `submit_answer` delegates through `delegate_for_id`. `deliver_remote` has ONE
    invocation, with no `--start-pmd` and NO skew continuation — so `:318`/`:956`'s
    one-operation rule does not apply here.
  - **REFUSE a second submit** for the same ssh target, registry and session while the first is out,
    and retain the second exactly as typed. NOT FIFO: enqueuing even after the first succeeds can
    deliver the second after the conversation, the pane or the human's intent has changed. An ssh
    loss is outcome unknown — preserve the first for inspection, never auto-retry, and say to check
    the far pane before sending either.
  - **`RowKey` ALONE CANNOT DO THE CLEANUP.** `begin_send` REMOVES the cached draft into the
    composer, `Esc` moves it back, and `restore_send_draft` replaces its map entry blindly. So a
    dispatch must carry the submitted text or a composer revision AND its form tag: the first send's
    success may consume only itself — never close a reopened or edited second, change its
    board-return flag, overwrite its status or clear its draft — and its failure must not restore
    the first over the second, nor recreate it for a row since removed. `submit_send` does all the
    success effects in one arm today, so this needs an explicit Pending path.
  - **DECIDE WHAT "CONFIRMED" MEANS** before writing it: exit 0 is accepted today even with no
    parseable detail, so either that exit-code contract stands or a valid far document is required —
    and the draft clears only on whichever is chosen.
  - **Regression it suggested:** stall the first send, `Esc` and reopen the same row, type a second,
    submit while the first is pending, then complete the first as success, refused and unknown in
    turn. Assert ONE ssh call, the second surviving intact, no local write, and no ack for a mere
    dispatch.

  **THE SCHEDULER'S WRITES ARE DONE (2026-12-30).** `dispatch_schedule` + `drain_sent_schedules`
  carry the key, the tag, the landing spot and the duplicate refusal, and the measured 40.2 s freeze
  is gone for tab 3. → `docs/decisions.md`, "a delegated write runs off the render thread, under a
  key". WHAT IS LEFT is the five `remote_ops.rs` call sites, each needing its own duplicate rejection
  before it moves — `session --message` (`:809`) types TWO turns on a duplicate and is the one that
  most needs the gate, while `:318` and `:956` are compatibility continuations that must stay inside
  one operation. Session create still has no id to key on.

- [ ] **Remote audit and steering reads also run inline.** `remote_ops.rs:397` and `:451` execute on
  the render thread (bounded, unlike the writes). Scope correction from the same review: moving the
  WRITES off the thread does not make every remote key non-blocking, so a change claiming that is
  incomplete.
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

## found by inspection, not reproduced (1) — the spawn-broker lock's edge

Found by `pmtui-codex` on 2026-12-29, reviewing "a job is removed under the broker lease, whoever
asked" (`docs/decisions.md`, 2026-12-29). It states it did NOT reproduce it, and that it does not
defeat the ordinary same-path test for an extant job row. Recorded rather than fixed because it
widens the lock's scope, and that is a design question.

Its sibling — `remove` deciding whether it needs the lease from its pre-lock snapshot — is FIXED, and
by neither proposed fix: the fence is the registry write lease. → `docs/decisions.md`, "a removal's
fence is the registry write lease, not the broker lock" (2026-12-30).

- [ ] **A symlink alias to the registry is a second lock.** The broker lock path is derived from the
  registry's SPELLING (`src/lease.rs:133`), `session_cli.rs:571` returns that spelling verbatim, and
  `Registry::load` follows file symlinks. So two processes naming the same registry through
  different paths each take their own lock and both broker. **Fix:** canonicalise the registry path
  before deriving the lock, or refuse a registry argument that is a symlink. Weigh against the
  blast radius: every lock path in the product is derived this way, not only this one.
## observed, not yet diagnosed (6)

- [ ] **src/bin/pmtui/tests/broker_headless.rs:262** · `a drain test races its own launch`
  - **Claim** — `a_drain_keeps_running_until_the_request_it_found_is_answered` sometimes finds the
    status "dashboard spawned service-2 from service" where it expects "draining: ". Seen on macOS in
    2 of 3 full runs of a branch and 1 of 2 of unmodified `main` at ac2b6ea; 5/5 alone.
  - **Fix** — not diagnosed. The last of the 12 frames can finish the launch, whose status replaces
    the drain's. Decide which status a person should see before changing the test.

- [ ] **src/bin/pmtui/tests/schedule.rs** · `two Scheduler tests fail on every macOS run`
  - **Claim** — `an_edited_task_returns_to_the_form_flattened_and_a_failure_keeps_it` compares a
    `/var/…` temp path with its canonical `/private/var/…`;
    `the_form_draws_the_ghost_the_candidates_and_the_focused_time_hint` looks for `/alpha/` in the
    first 60 columns of a row that a long temp path fills. Tests only, and unmodified `main` too.
  - **Fix** — canonicalize the temp directory in the first, and widen the frame in the second.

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
  - **THE ONE IN-REPO FIX, AND WHAT IT COSTS (read 2026-12-30, not applied).** Nothing in this repo
    can retry GitHub's allocator, so the only lever is to stop needing the scarce runner: build
    `aarch64-apple-darwin` ON the Intel leg, which the Xcode toolchain cross-compiles without a
    second allocation. THE PRICE IS THE ONLY ARTIFACT CHECK THERE IS. `release.yml:199-212` states
    it plainly — "Every matrix entry builds natively, so what ships can be run where it was made"
    — and the smoke test extracts the tarball as a human would, asks `pmd --version` to match the
    tag and `pmtui --help` to start. The comment also says "nothing else in either workflow looks at
    the artifact at all", so cross-compiling would ship the arm64 binary with NOTHING having run it.
    That trades a guarantee for queue luck, so it is the owner's call and not a quiet workflow edit.
    A variant that keeps both — cross-compile, then smoke-test on an arm64 runner — still needs that
    runner, so it buys nothing unless that check is allowed to be non-blocking.
  - Also recorded by the annotations above and not to be conflated: on at least one attempt
    `release` itself failed with an Internal server error rather than skipping. Recovery for the
    SKIP case is already written down — re-run CI for the tagged SHA, then re-run the release
    workflow (`AGENTS.md`, "AFTER TAGGING A RELEASE").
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
  - **NARROWED (2026-12-30) by the scheduler's own server.** A SCHEDULED job no longer reaches this
    strand: `scheduler::job_socket` gives those jobs a server of their own and `keep_server_answering`
    sets `exit-empty off` on it BEFORE the launch, precisely so the server outlives its last pane and
    can still answer. → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and
    the done signal is not evidence". What is left is an agent's CHILD job on a server holding
    nothing else, which in ordinary use is not the agent server — it hosts the human's terminals.
  - **Fix** — independent evidence that a server ENDED, which is not a reread of its socket; or an
    explicitly CHOSEN retention policy for a row nothing can place. Keep the two authorities. NOT
    `exit-empty off` on the agent server: that is server-wide, so it would silently change the
    lifetime of a server a human attaches panes to, which is the reason the scheduled jobs got a
    server of their own instead.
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

## accepted bounds (3) — recorded, not open defects

A finding whose blast radius was traced and journaled, kept so nobody re-derives it as a bug. It is
NOT in the open list because there is nothing to decide: the bound is the answer.

- **the scheduler** · `a retimed entry still launches, and an edited task still runs as read`
  - **Claim** — the request carries neither the `at_sod` it was fired for nor the entry's task text,
    so changing either after the sweep has staged a job does not stop or alter that job. Raised as
    two open rows while closing codex's review of the folder scheduler.
  - **Why it is a bound and not a defect** — `docs/decisions.md`, "a scheduled task belongs to a
    folder, and firing one makes no session" (2026-12-29) settles it: THE COMMIT POINT IS THE
    SWEEP'S READ of the entry list, and a save is not live revocation of a sweep in flight.
    Comparing the time would stop a run a human may well want to finish after retiming it;
    comparing the task would lose that day's run for an edit made between firing and launch. Both
    "fixes" contradict a decision that has its own evidence.
  - **What IS live** — the folder. The broker re-checks that an enabled entry names it, so
    withdrawing a folder does stop a request already published. That is the revocation the product
    offers, and it is deliberate.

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
