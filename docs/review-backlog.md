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

## a refused tier write can still have moved the dial (0)

- [x] **DONE 2026-12-31.** The dial is written AFTER the half that can be refused, so a contended
  registry lease leaves `config.json` untouched. The remaining failure is the benign one: a dial
  write that fails after the pause was lifted leaves the row enabled and Standard, which is a
  running session its human drives rather than one that looks driven and is not.
  → `docs/decisions.md`, "a refused tier write must not leave the dial moved".

## a guarded verb needs a row-instance token, and the derivable fields cannot supply one (0)

- [x] **DONE 2026-12-31.** `ProjectEntry.instance_id`, minted by the three registering writes,
  published on `SessionSummary`, captured at `d` and at `s`, compared through `--expect-instance` on
  `--remove` and `--message` before any kill, receipt, prune or keystroke. Four ordered refusals, the
  draft kept on every one of them, and a startup migration under a held lease.
  → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".

## a remote send names a row, not a terminal (0)

- [x] **DONE 2026-12-31**, by the same token. `SendTarget` carries the instance the composer found,
  `--expect-instance` travels with the text to the owning host, and the LOCAL send compares against a
  fresh read before `write_to_pane` — it cannot borrow the far check, because the dashboard types the
  bytes itself with no `pmtui session` in between.
  → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".

## the scheduler across hosts: what is not built, and what cannot be told apart (0)

- [x] **A delegated write blocks the dashboard, and the freeze is LOAD-BEARING.** **FIXED
  2026-12-31.** Every far write now dispatches off the render thread, and the INLINE PATH IS
  DELETED — `delegate_for_id`, `send_session_verb`, `session_write_in_flight` and
  `Delegation::Sent` are gone, so there is one door and one gate per far session. The verbs went
  in this order: `--message` (#263), `--pause`/`--resume`/`--tier` (#284), `--remove` and the
  queued `--fork` (#289), the create slot (#291), `--answer`/`--stop` (#293).

  The measurement that justified it — ssh stalled 40 s by a wrapper, `Esc` taking effect 40.2 s
  after `Enter` — and the refutation that made the in-flight gate load-bearing rather than
  cosmetic are both in `docs/decisions.md`; this row is not their home.
  → `docs/decisions.md`, "a delegated write runs off the render thread, under a key",
  "a dispatched removal retires its draft in the drain, not at the call",
  "a far create holds its form read-only, under a submission tag", and
  "the last inline write leaves the render thread".

## confirmed by measurement, FIXED (2026-12-31, the Scheduler form's tag-only closure)

- [x] **A still-open Scheduler form loses text typed AFTER a successful write.** **FIXED
  2026-12-31.** `ScheduleForm` records the three fields as SENT, and a completion closes the form
  only when the tag matches AND the form still holds that text — the rule the message composer has
  required since "a remote send leaves the render thread". The original defect, below, is kept for
  the measurement. `pmtui-codex`
  held a successful edit, typed more into the SAME open form, and let the answer arrive: the draft
  read `base first UNSENT`, the field closed, and the disk held `base first` — the later text was
  dropped. `app/schedule.rs:714` closes on a TAG match alone, where the composer's own rule
  (`docs/decisions.md`, "a remote send leaves the render thread") is a tag AND a text match, so a
  late answer cannot close a form the human has since edited.

  **PRE-EXISTING**, at `0449372f`, and NOT introduced by the cron work — the same review confirmed a
  true stale `--expect` correctly preserves both the competing rule and the typed form. Fix is the
  composer's comparison: close only when the tag matches AND the text is the text that was sent.

## found by inspection, not reproduced (0) — a test whose name may promise a path it does not take

- [x] **`p_on_a_paused_remote_row_resumes_it_too` may not take the path its name claims.**
  **SETTLED 2026-12-31, and it was a real defect.** The premise HELD — the listing's
  `enabled:false` does reach the view — so the doubt about `remote_view` was wrong. The test was
  weak for a different reason: it asserted only that SOMETHING reached the host, never which verb.
  Asserting the verb showed `--pause` crossing to a row that was already paused, because the
  already-paused refusal reads the LOCAL registry and a remote row is not in it.

  Fixed in `pause_session`, remote only. The test is now
  `p_on_a_paused_remote_row_is_refused_here_rather_than_paused_again` and asserts
  `nothing_in_flight` rather than a wording.
  → `docs/decisions.md`, "already paused is not a far write".

## found by inspection, not reproduced (1) — the spawn-broker lock's edge

Found by `pmtui-codex` on 2026-12-29, reviewing "a job is removed under the broker lease, whoever
asked" (`docs/decisions.md`, 2026-12-29). It states it did NOT reproduce it, and that it does not
defeat the ordinary same-path test for an extant job row. Recorded rather than fixed because it
widens the lock's scope, and that is a design question.

Its sibling — `remove` deciding whether it needs the lease from its pre-lock snapshot — is FIXED, and
by neither proposed fix: the fence is the registry write lease. → `docs/decisions.md`, "a removal's
fence is the registry write lease, not the broker lock" (2026-12-30).

- [x] **`src/bin/pmtui/app/drain.rs`, `src/bin/pmtui/session_ops.rs`** · `the broker yield request is
  one marker shared by every waiter, and a killed waiter leaves it behind` — **FIXED 2026-12-31.**
  The lock IS the request now: each waiter holds a SHARED `flock` on a per-registry
  `.spawn-broker.waiters` file while it waits, and the holder probes with a non-blocking EXCLUSIVE
  attempt. Overlapping waiters each hold their own and the kernel releases a dead one's, so both
  measured failures are answered by construction; nothing reads `/proc`, so macOS works. The marker
  API is deleted. → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by
  describing itself".

- [x] **`src/bin/pmtui/broker_loop.rs`** · `a draining broker's self-refresh is measured in ONE state`
  — **CLOSED 2026-12-31, the same day it was opened.** `pmtui-codex` ran all three on merged
  `12b3cc8` using a private COPY of the broker under the existing `scheduler_server` fixture, so the
  test runner never replaced itself: four scenarios in 8.13s. `Claimed` and `Staged` each gave the
  same pid, a new inode, exactly one engine invocation, `Done` and zero rows; a non-executable
  replacement at `Ready` left the old broker holding the lease and harvesting `Done` with one launch;
  under contention it exited `Contended` and a successor harvested `Done` with still one launch.
  It also found a real defect doing it — 18 failed exec attempts and 36 log lines in one drain — now
  fixed by backing off only on failure. The cheap in-process halves landed too.
  → `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".

- [x] **`src/bin/pmtui/session_ops.rs`** · `a row whose tmux server is genuinely gone still needs a
  person, and there is no way for them to say so`
  - **Claim** — where a launch records a server that has since died, `remove` refuses for ever.
    `--launched-on` is read ONLY for a row whose records name no socket, and a scheduled entry's
    socket is reoccupied by its next firing (`scheduler::job_socket` reuses one name per entry with
    `exit-empty off`), so `AnotherServer` is permanent rather than transient.
  - **Evidence (2026-12-31, a user's own fleet)** — their row recorded `3962112:1798736400`;
    `pm-sched-1de390641014d42f` was answered by `941706:1798746001`; `/proc/3962112` was absent.
    Every route refused.
  - **TWO FIXES FOR THIS WERE TRIED AND REVERTED, both destructive.** Do not re-derive them from the
    code: reading an empty address, or an absent pid, as proof of death both let a removal destroy a
    LIVE job's checkout and publish `cancelled` for it. `pmtui-codex` reproduced each against real
    tmux. → `docs/decisions.md`, "an address proves nothing about a server, and /proc proves nothing
    about another namespace".
  - **FIXED 2027-01-01 as `session --forget --yes`**, the second of the two shapes this row
    offered. The first — widening `--launched-on` to a socket nothing answers — is REFUSED: it makes
    the existing destructive path reachable on the strength of silence, which is precisely what the
    two reverted fixes above did wrong. With `--launched-on` the person attests an identity and the
    product then destroys; with `forget` the person attests nothing and the product destroys
    nothing.
  - It drops the row and the registry entry, kills no terminal, writes no receipt, prunes no
    worktree, purges no state, and NAMES what it kept. It takes the spawn-broker lease for a job row
    and accepts an unlocked registry lease, because its whole scope is the row. `--expect-instance`
    qualifies it. All three dead-end refusals now name it — a capability nobody is told about would
    not have closed this row.
  - **IT REFUSES WHILE A PANE OF THAT NAME IS RUNNING ON THE SOCKET IT WAS GIVEN**, which the Mac
    session's review is the only reason it does — over two rounds. `sweep_orphan_loops` ends every
    `pm-*` session with no row, so the first shape of this verb was a DELAYED KILL: real panes on
    macOS kept running through the forget and died at the next pmd start, against a control that
    survived it. The SECOND shape gated on `reach_for_removal`, which answers a different question —
    whether a kill could be bound to the right server — and so let every unplaceable endpoint
    through, including the very row this verb exists for. A dead or silent server still passes.
    → `docs/decisions.md`, "a row is forgotten without a claim about its child".

- [x] **A symlink alias to the registry is a second lock.**
  - **FIXED 2027-01-01, AND IT WAS WORSE THAN THE LOCK.** The same spelling derives
    `<registry>.scheduler`, so an alias also gave the fleet a second REQUEST DIRECTORY, each broker
    watching only its own. That is silent lost work, where two brokers are merely a race.
  - `lease::canonical_registry` resolves inside the derivation, at the three choke points each
    family funnels through, so the product and its tests compute every path from one function. The
    blast radius this row warned about turned out to be the argument FOR that layer rather than
    against it: canonicalising the `--registry` argument instead would have made a test's own
    tempdir-derived path disagree with the product on macOS, where `/var` is a symlink.
  - **VERIFIED BY NEUTRALISING IT**: all three new tests fail with the resolution stubbed out, and
    the lease test HOLDS the lease under one spelling and probes the other, because a lock is per
    inode and two equal strings would not prove the kernel agrees.
  - **THE MAC SESSION'S REVIEW FOUND TWO THINGS THIS ROW DID NOT.** A SAVE through an alias replaced
    the link with a regular file, so one fleet became two registries that diverged in silence — on
    every build before this one, and it made the lock fix moot after the first write. And a HASHED
    name cannot be resolved without renaming it, so the singletons and the job socket keep the
    literal spelling: a new build would otherwise not see the singleton a running old pmd holds,
    measured on macOS and true on this devbox, where `/home` links to `/local/home`.
  - Two doc comments claimed this already held — `spawn_broker_lock_path` and the lock comment in
    `fire.rs` — and one paragraph of the decision entry claimed there was no upgrade window. All
    three corrected. → `docs/decisions.md`, "a derived path is only as unique as the
    spelling it came from".
## confirmed by measurement, unfixed (2027-01-02, a dialog hides a decision)

- [ ] **A local permission dialog hides an open Publish stop from the header and the Task board.**
  - **Claim** — an enabled Standard row with ONE open Publish stop and a live Claude pane showing a
    stable permission dialog keeps the stop, but the header counts no decision and the board lane
    reads Working. The same row with the same stop and a settled quiet prompt counts the decision
    and lands in NeedsYou.
  - **Measured by `pmtui-codex`** against private-tmux probes on merge base `d1364ec` AND on the
    first head of #330: after FOUR dashboard refreshes the row held one stop, the header read
    `needs=0, running=1, idle=0, stuck=0`, and the lane was Working. It PREDATES #330 and survives
    `e6ae5de` unchanged, so it is not that change's doing.
  - **The source path it traced** — `tmux/send_gate.rs:103` classifies a dialog as Busy, which
    reaches `app/refresh.rs:265,286`, and from there `render/status.rs:13` and `app/board.rs:6`.
    A dialog is not WORK, and the pane-input gate is a different question from the posture: the
    gate answers "may I type here?", where a dialog and an unsent draft are both Busy.
  - **Acceptance** — the header counts the outstanding decision and the row stays in Needs You for
    as long as the stop is open, INCLUDING while the pane rejects input. `pmtui-codex`: "No change
    to the pane input gate is needed for that result."
  - **Why it is not in #330** — that change makes an undriven row's WORD follow its pane, which is a
    different defect in the same area, and folding an unmeasured fix for this one into it would put
    two claims behind one review. Raised here so the next reader starts from the probe rather than
    from the theory.

## observed, not yet diagnosed (7)

- [x] **tests/integration/autopilot_dial.rs:529** · `the dial test trusts a sort order it does not set`
  - **FIXED 2027-01-01, AND THE COMMENT WAS THE WRONG PART.** `row_order`'s tiebreak below host,
    needs-you and enabled is `Reverse(last_activity)` — newest active first — and the label only
    breaks a tie BELOW that (`render/rows.rs:286-302`). So the premise "`a-loop` sorts FIRST at every
    posture rank" was false, and the failing capture's `z-ctl` (2s) above `a-loop` (19s) was the
    product behaving correctly. The suspicion in this row was right.
  - `pmtui_fixture::select_row` now puts the selection on the named row by walking the list from the
    top and reading the PREVIEW TITLE, which is the only on-screen statement of the selection that
    does not depend on where the `▸` is drawn. The dial test calls it before every `m`.
  - **VERIFIED BOTH WAYS**: the test passes with `select_row(…, "a-loop")` (73.9s, real tmux), and
    pointing the same call at `"z-ctl"` fails with "`m` should turn autopilot ON for a-loop". So the
    helper is load-bearing rather than decorative, which a passing run alone would not show.
  - **Claim** — `autopilot_off_stops_the_nudges_without_killing_the_session` failed once in CI on
    PR #291 with `m` having landed on `z-ctl` instead of `a-loop`: the capture showed `z-ctl`
    `monitoring [A] · every 5s` and `a-loop` `offline [S]`, with the `▸` on `z-ctl`. The run's own
    local twin was 84/0 on the same commit, and the re-run after an unrelated push passed, so it is
    intermittent.
  - **Why it is suspected, not proven** — the test's comment (line 526) states the premise:
    "`a-loop` sorts FIRST at every posture rank the driven row can reach, and `z-ctl` stays Fresh
    (rank 2) ... so the selection, which starts at 0 and is never moved, is always `a-loop`". But
    the failing capture lists `z-ctl` (2s) ABOVE `a-loop` (19s), which is what a newest-first
    tiebreak between two same-rank rows would do — `rows_within_a_machine_run_newest_active_first`
    names that rule. Before `m` lands, nothing has driven either row, so both are at the same rank
    and the premise has nothing to stand on.
  - **Fix** — do not change the sort. Either press `m` on a row the test has SELECTED explicitly,
    or assert the selection before pressing. Read `row_order`'s tiebreak first: if same-rank rows
    really are newest-first, the comment is wrong rather than the product, and PR #291's green
    re-run means this costs a CI cycle rather than correctness.


- [x] **src/bin/pmtui/tests/broker_headless.rs:262** · `a drain test races its own launch`
  - **FIXED 2027-01-01, AND THE NUMBER THIS ROW WAITED FOR WAS DERIVABLE ALL ALONG.** The row said a
    macOS run was needed for the frame count. A refresh lands when the clock has advanced
    `REFRESH_MS` and a frame advances it by `READINESS_GAP_MS`, so six frames end ON a refresh. Read
    off the two constants, which is neither blind nor platform-specific.
  - The test now writes the exact macOS line into `app.status` and asserts a later refresh replaces
    it, so the recovery is tested on every platform rather than only where the launch wins the slot.
    The two substantive assertions above it are unchanged.
  - **VERIFIED BY REMOVING THE WRITE**: with `app.status = format!("draining: {why}")` deleted the
    test fails on the reason never reaching a person — the half this row said must not be dropped.
  - **The Mac session closed the hunt: 0 failures in 10 full suite runs** on current `main` plus the
    #309 fixes, every log kept. So this is a correctness fix to an assertion that asked for
    something the product never promised, not a regression gate. The second question the row
    asked — how many frames past the twelfth — is answered by the constants, not by a failure.
  - A trap worth knowing: each `run_frames_draining` call starts a fresh run with its own clock, so
    a run shorter than one refresh period reaches no refresh. Two-frame steps were tried here first
    and read as the product failing to recover. → `docs/decisions.md`, "a drain does not own the
    status slot".
- [x] **src/bin/pmtui/tests/schedule.rs** · `two Scheduler tests fail on every macOS run`
  - **Claim** — `an_edited_task_returns_to_the_form_flattened_and_a_failure_keeps_it` compares a
    `/var/…` temp path with its canonical `/private/var/…`;
    `the_form_draws_the_ghost_the_candidates_and_the_focused_time_hint` looks for `/alpha/` in the
    first 60 columns of a row that a long temp path fills. Tests only, and unmodified `main` too.
  - **Fix** — canonicalize the temp directory in the first, and widen the frame in the second.
  - **HALF FIXED (2027-01-01), AND THE OTHER HALF IS NOT A TEST BUG.** The first is done:
    `folder_of` canonicalizes the expectation, because `resolve_folder` canonicalizes every folder
    it stores, so the product was right and the expectation was wrong.
  - **THE SECOND HALF'S PRESCRIBED FIX IS REFUTED, and so was my own.** Reproduced on Linux by
    nesting the test's folder under `private/var/folders/zz/abcdefghij0123456789`, which is the
    macOS shape. The captured frame shows what actually happens:

    ```
    │  > Folder  piQjXWJ/private/var/folders/zz/abcdefghij0123456789/al…   │
    │            …XWJ/private/var/folders/zz/abcdefghij0123456789/alpha/   │
    ```

    `/alpha/` is on the CANDIDATE line, not the Folder row. With a long value `caret_view(cols)`
    fills the field, so `form_row`'s `room = cols - text_cols(view.left)` falls to about zero and
    the inline ghost is truncated away entirely. **Widening the frame cannot help**: the overlay is
    a FIXED 72 columns (`draw_overlay_frame(f, area, 72, …)`), so a wider pane does not widen it.
    My own first fix — slice the whole line instead of 60 characters — is refuted by the same
    capture, and passed locally only because a short Linux temp path leaves room for the ghost.
  - **SO THIS IS A PRODUCT LIMITATION, not a test defect.** On ANY deep folder path the folder
    completion ghost is invisible, on every platform; macOS only makes it certain because its temp
    root is long. The test was accidentally the only thing reporting it.
  - **Fix** — reserve room for the ghost before windowing the caret view, so a completion is offered
    whatever the value's length. Do NOT weaken the assertion to "`/alpha/` appears somewhere in the
    frame": the candidate list already satisfies that with the ghost entirely absent, so it would
    tick this row while the feature stayed broken.
  - **BOTH HALVES ARE FIXED ON `main` AS OF #305, AND NEITHER IS CONFIRMED ON macOS.** The
    expectation now canonicalizes (`folder_of`) and the ghost's room is reserved before the value is
    windowed. Both were verified on Linux, the second against a folder nested to the macOS shape.
    TO TICK THIS ROW, run on macOS and paste the result:

    ```bash
    PATH=/usr/bin:/bin:/opt/homebrew/bin:$HOME/.cargo/bin cargo test --bins -- \
      an_edited_task_returns_to_the_form_flattened_and_a_failure_keeps_it \
      the_form_draws_the_ghost_the_candidates_and_the_focused_time_hint \
      a_deep_folder_still_gets_its_completion_drawn_on_the_folder_row
    ```

    All three passing ticks the row. Any failure: paste the PANIC, not a summary — the frame it
    prints is what says which cell was wrong.
  - **TICKED 2027-01-01. The macOS run was done and it FAILED FIRST, which is why the row is closed
    honestly rather than optimistically.** Two of the three passed. The ghost test failed because it
    read 60 columns and a macOS temp folder needs 62 — the PRODUCT was right, the ghost is drawn —
    and `a_distant_occurrence_keeps_the_next_column_inside_its_budget` failed on its own zone and
    temp-folder assumptions. Both are fixed in #309: the cell is read to its border with
    `split('│')` instead of by a column count, and the zone is pinned with
    `tz_offset_secs = Some(0)`. The pin was mutation-checked — removing it makes the test fail under
    `TZ=Asia/Kolkata`.
  - All 68 `tests::schedule` tests now pass on macOS under Los Angeles, UTC and Kolkata, and 144 on
    Linux. The product limitation this row found — a deep folder path hiding the completion ghost —
    was real, was fixed in #305, and is now confirmed on the platform that reported it.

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
    THIS SECOND MODE IS NOW MEASURED, on v0.5.12, and it looks NOTHING like the allocator one. All
    four builds SUCCEEDED, `darwin/arm64` included, and the `release` job failed on
    `HTTP 500 (https://api.github.com/repos/hung-phan/pmtui/releases/507446277)`. The id in that URL
    means `gh release view` had found a release, so the 500 came from the UPLOAD — and the release
    was GONE afterwards, 404 by id and absent from `gh release list`. So a 500 here can leave no
    object at all rather than a partial one, and `gh run rerun --failed` then takes the `create`
    path and publishes. One rerun of the job alone was enough; no re-tag, and no CI re-run either,
    because the gate had already passed.
    READ THE FAILING JOB, NOT THE RUN. `build darwin/arm64 = cancelled` with `steps=0` is the
    allocator. `release = failure` with an HTTP 5xx is GitHub's API, and a rerun of the job is the
    whole remedy.
  - **THE OWNER ANSWERED, 2027-01-01: LEAVE IT AS IT IS.** Asked whether to cross-compile
    `aarch64-apple-darwin` on the Intel leg and give up the only artifact check, the answer was
    "leave it as it is for now; raise it again if a release needs more than three attempts". So the
    native build and its smoke test STAY, and this row is not to be reopened on a single bad
    release. THE TRIGGER IS A COUNT: more than three attempts on one release's arm64 leg. v0.5.7,
    v0.5.8 and v0.5.9 each allocated on their first attempt. v0.5.10 was cancelled at 15:00 with
    `steps=0` and its ONE rerun allocated and built, so it sits at two attempts. v0.5.11 allocated
    first try again, in about five minutes. Five releases, four first-try: the rate is not monotonic,
    which is what "intermittent and external" already says.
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
  - **SEEN AGAIN 2026-12-31**, under the full `cargo test` on `feat/waiter-lock`, and the panic was
    STILL not captured — because I was grepping the run for `test result: FAILED` instead of keeping
    its output, so the panic text scrolled past. Three immediate reruns of the lib suite and one of
    the test alone were all green, so it remains intermittent and timing-shaped. Occurrence count is
    now at least two.
  - **HUNTED 2027-01-01, AND IT DID NOT REPRODUCE.** 55 serial runs with each run's output kept in
    its own file — 25 of `cargo test --lib` (`/tmp/flakehunt/run_N.log`) and 30 of the full
    `cargo test` (`/tmp/flakehunt2/full_N.log`) — ZERO failures. So the rate is under roughly 1 in
    55 serial runs, and both sightings were under the full suite while something ELSE was loading
    the machine (a `cargo-llvm-cov` teardown the first time). That points at contention outside the
    test rather than anything in its own logic, and it is a rate bound rather than a cause.
  - **A HYPOTHESIS IS DELIBERATELY NOT SHIPPED HERE.** `ETXTBSY` from a sibling's `fork` inheriting
    the stub's write fd fits the evidence and has none of its own, and `probe_version` returns
    `None` for BOTH a spawn failure and a timeout — so the failing assertion cannot tell them apart
    even when it does fire. A fix written against that guess would be untestable by construction.
  - **Fix** — unknown until it is seen again. Next occurrence, capture the panic; a flake that fails
    CI costs a whole run, and `release.yml` gates on CI's `verify` for the tagged commit.
    **AND THE WAY TO CAPTURE IT IS TO STOP GREPPING THE LIVE RUN.** Write the suite's output to a
    file and grep the FILE, so the panic survives the run that produced it. Twice the cost of this
    row was my own invocation, not the flake; the 2027-01-01 hunt did keep its files, which is how
    it can report a bound instead of a third anecdote.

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
  - **THE DIALOG HALF IS FIXED 2027-01-01.** `supervisor_selects_a_live_multi_choice_...` read the
    answered dialog again on the fixture's 1s cadence. → `docs/decisions.md`, "the dialog test runs
    at a cadence the product sets". WHAT KEEPS THIS ROW OPEN is the separate `autopilot_dial` failure
    described below, and one sighting of `supervisor_answers_from_the_goal_over_real_tmux` failing at
    `the supervisor's reason must reach the worker`: the typed log held only a nudge that quoted the
    shortened `last_status`. That log is appended to, so a second nudge did not replace the first.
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

  - **WHAT A macOS RUN IS NEEDED FOR (added 2027-01-01).** This is an IGNORED integration profile, so
    the ordinary suite never touches it. Run it serially, in its own worktree with its own target
    directory — rebuilding in a checkout while this suite is executing the binary it built breaks a
    gallery test, measured on 2027-01-01:

    ```bash
    git worktree add --detach /tmp/pmtui-macos "$(git rev-parse origin/main)"
    cd /tmp/pmtui-macos
    for i in $(seq 1 5); do
      CARGO_TARGET_DIR=/tmp/pmtui-macos-target PATH=/usr/bin:/bin:/opt/homebrew/bin:$HOME/.cargo/bin \
        cargo test --test integration -- --ignored --test-threads=1 > /tmp/js_$i.log 2>&1
    done
    grep -l FAILED /tmp/js_*.log; grep -h -A 6 "panicked at" /tmp/js_*.log | head -30
    ```

    Paste the panic verbatim. The row already holds one captured `last_status`; a SECOND capture is
    what would separate the bundled `autopilot_dial` failure from this one, which the row says
    deserves separating.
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

## accepted bounds (4) — recorded, not open defects

A finding whose blast radius was traced and journaled, kept so nobody re-derives it as a bug. It is
NOT in the open list because there is nothing to decide: the bound is the answer.

- **the scheduler** · `a far task cannot be put back to the default agent or model`
  - **Claim** — the Scheduler form can set Agent and Model on a task anywhere, but clearing either
    back to `(default)` works only on this machine. A delegated edit is refused, naming the limit.
  - **Why it is a bound and not a defect** — `pmtui schedule --edit` applies a flag it was given and
    changes nothing for a flag it was not, so THE ABSENT VALUE ALREADY MEANS "leave it alone" and no
    spelling is left for "clear it". A sentinel (`--agent default`) would add a value a real engine
    name could one day collide with, for a want that is rare: the task got its engine from somebody
    who chose it. The way out is to remove the task and make it again on that host.
  - **What IS live** — every other field. A far edit sets an agent, changes one, and retimes or
    retexts the task, all under `--expect`. Only the clear is refused, and the whole save with it,
    so a person cannot be told a change landed when half of it could not.
  - → `docs/decisions.md`, "the Scheduler form names the engine and the model" (2027-01-01).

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
