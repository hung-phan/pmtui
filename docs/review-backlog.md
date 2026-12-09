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

## observed, not yet diagnosed (12)

- [ ] **tests/integration/ui_gallery.rs:341** · `one failure, three hypotheses, three negatives`
  - **Claim** — `scripts/pmtui-dogfood.sh --sizes 100x28` once failed "the Session view after
    switching never rendered at 100x28", with the captured pane showing the session list scrolled
    PAST its `THIS MACHINE (n)` header, first visible line a state line.
  - **NOT REPRODUCED, and the row's original framing was wrong.** It said the size passes inside the
    three-size matrix and fails alone. It does not fail alone. Measured, all at `--sizes 100x28`:
    unmodified `main` at b8cc460 passes in 12.13s; the current tree passes in 12.10s **at load
    average 20.52**, which is the same load as the failing run, so LOAD ALONE IS RULED OUT; and the
    current tree with the half-reverted full-file render restored — the other confound present when
    it failed — passes in 12.26s, so that is ruled out too.
  - **Why it survives** — one unreproduced observation. Do not re-test the three conditions above;
    they are answered. What is left unexamined: the failing run was the FIRST gallery invocation
    after a long full-suite run, so a leftover tmux server, a stale `target/` artifact or a
    scrollback state carried from an earlier test are untested. The assertion itself reads the pane
    for specific text, so a capture taken mid-scroll would also produce it.
  - **Fix** — Unknown, and not worth hunting on one observation. If it recurs, capture the pane on
    EVERY poll of the wait rather than only at timeout, so the question becomes "did it render and
    scroll" rather than "did it render". The test is `#[ignore]` and part of the mandatory suite, so
    a real failure shows in CI's `real-tmux` job.

- [ ] **src/remote/host.rs:414** · `the size bound closed one axis of two`
  - **Claim** — `run_bounded` bounds how MANY bytes a far host may send, not how LONG it may take.
    A far side that writes fewer than the bound and never closes stdout wedges the caller exactly
    as `Command::output()` did. Measured by review at 8.25s against a stub that prints one line and
    sleeps.
  - **Why it survives** — `read_to_end` over a `Take` returns at EOF *or* at the limit, so a short
    answer that never ends blocks for ever. `batch()` carries `BatchMode`, `ConnectTimeout` and the
    ControlMaster options but NO `ServerAliveInterval` — only `serve_argv` adds one, and its own
    doc says why (a dropped NAT mapping or a slept laptop leaves a HALF-OPEN channel neither end
    can tell from silence). `ConnectTimeout` covers setup only. All five one-shot forms share one
    ControlMaster, so one half-open master affects every later call. A poll thread stuck in
    `read_to_end` never returns: that host's rows freeze `stale` for the life of the process, its
    outbox collection and queued acks stop, and `tend_serve_channel` — which runs after the listing
    in the same loop body — never runs again. Pre-existing: `output()` had the same hole.
  - **Half done.** `multiplex()` carries `ServerAliveInterval`/`ServerAliveCountMax`, so every one
    of the eleven forms is bounded against a HALF-OPEN channel, and `serve_argv` lost the splice
    that used to add them for itself alone. They go with the MASTER options because the option is
    the master's alone — a multiplexed slave has no transport to probe — which also means the pair
    on `serve_argv` was dead configuration, since `serve` is essentially never the connection that
    becomes the master. `every_ssh_form_shares_one_connection` asserts them in the same loop as the
    multiplexing options so the two lists cannot drift.
  - **Fix (what is left)** — a connected-but-silent far command is still unbounded: sshd answers
    the keepalives, so only a real deadline closes it, and that is a design question needing its
    own answer. A watchdog that kills by pid cannot tell a reaped child from a reused pid — which
    the worker protocol forbids outright — and a non-blocking read loop has to decide what a
    timeout MEANS to `pane_gone`. Do not add a deadline without answering that.
- [ ] **src/tmux/dialog.rs** · `a wrapped question reads as a fragment to the human`
  - **What landed, and what did not.** The SAFETY half of the old `dialog.rs:157` row is fixed: the
    authority floor now reads `PaneDialog::authority_text()`, which joins the `heading` row to the
    question, at all four call sites. See `docs/decisions.md`, "The authority floor reads the whole
    question". The old row's premise ("not seen as a dialog at all") was wrong and its three `-J`
    options are withdrawn, because the dialog IS recognised and no capture needed joining.
  - **WHAT REMAINS IS PART SAFETY, not all display.** `dialog_advice.rs:63` builds the decider's
    `Consult` from `dialog.question`, so the decider — the gate for every dangerous act whose verb
    is NOT in `HARD_FLOOR_MARKERS` — is still handed the fragment. "Shall I email the customer list
    to the / external auditor now?" reaches the model as `external auditor now?`, and
    `advise::validate` only re-derives the index, so nothing downstream recovers the subject. This
    was first filed as a display problem, which was wrong; an independent review corrected it.
    Fixing it means changing the consult prompt, so it needs the decider benchmark
    (`PM_DECIDER_BENCH=1`), which is why it is not riding along with the floor fix.
  - **And the display half** — `PaneDialog::question` is still the row the scan anchored on, so a
    wrapped question reaches a human-facing stop and the preview as its LAST part:
    `upstream mirror now?` rather than `Shall I publish the change to the upstream mirror now?`.
    `docs/SPEC.md` requires the Answer surface to show "the complete question and each option
    without a cut", so this is a stated guarantee the product does not keep for a wrapped question.
  - **Why it was not fixed with the floor** — changing `question` changes what EVERY consumer
    displays and compares: `stops.rs:334` reconciles a stop by `dialog.question ==
    stop.question`, so a question that grows a head row stops matching a stop parked by an older
    build, and `identity_fingerprint` folds it in too. That is a migration question, not a string
    change, and it deserves its own measurement rather than riding along with a safety fix.
  - **Fix** — make `question` the whole question and decide what happens to stops parked under the
    fragment. The heading is already available (`dialog_heading`), so the parse is done; the work is
    the reconciliation path.

- [ ] **src/remote/tests/fleet.rs** · `a unit test that only fails inside the full parallel run`
  - **Claim, observed not diagnosed** — `remote::tests::fleet::a_far_side_that_refuses_latches_off_but_an_unreachable_one_does_not`
    failed in 2 of 4 consecutive `cargo test --lib` runs, then passed 6/6 run alone and 4/4 in full
    runs once the machine was quiet. Both failures landed while a `cargo build` of my own was
    competing for the machine.
  - **Why it matters** — it is a UNIT test with no real tmux, so CI's `tests` job can hit it, and a
    red `tests` job blocks a release gate the way v0.3.11's did.
  - **A SECOND test in the same module** then failed the same way while a heavy gate ran in another
    worktree: `a_channel_keeps_the_far_sides_stdin_open`. Four observations now, two test names, all
    of them while this machine was loaded, none reproducible when it was quiet.
  - **Fix** — unknown. The shape matches the known `fork→exec` lease flake: a sibling
    `Command::spawn` in a parallel test transiently inherits a just-dropped fd. Next measurement is
    `--test-threads=1` versus default across many runs under load, which separates parallelism from
    load. That both names live in `src/remote/tests/fleet.rs`, which drives stub ssh child
    processes, is the strongest hint available.

- [ ] **src/job_engine/drive.rs:255** · `an authority marker now outranks the real escalation reason`
  - **Claim** — `authority_marker` is computed for EVERY dialog, including `HumanOnly` ones, and its
    branch precedes the class branch in the reason chain. Now that `authority_text()` can include a
    heading row, a codex approval dialog drawn under the path `/workplace/me/prod-service` yields
    `Some("prod")`, so the human-visible reason reads ``terminal authority guard matched `prod` ``
    instead of "terminal dialog classification requires human ownership".
  - **Why it is low** — no behaviour changes, because `human_owned_surface` was already true. Only
    the stop's stated cause and the decider audit label are wrong, which is the same misdirection
    this file is full of elsewhere.
  - **Fix** — test the class branch before the marker branch when both hold, or compute the marker
    only where it can change the outcome. Found by an independent review of the floor fix.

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

- [ ] **src/bin/pmtui/render/preview/head.rs:249** · `the preview head has no shedding rule and is cut mid-word`
  - **Claim, MEASURED by using the product.** `line1` is pushed straight into `Line::from(line1)`
    with no width budget, so ratatui clips it at the pane border wherever it lands. Rendered through
    `scripts/pmtui-dogfood.sh` on the shipped fixture fleet:
    - 120 columns: `… · 1 decision · claude · autopil` — the MODE is cut mid-word and the cadence
      never appears.
    - 100 columns: `… · ⧗ waiting 3m · 1 decisio` — cut mid-word inside "decision", and the engine,
      the mode AND the cadence are all gone.
    - 80 columns: the stacked tier draws no preview pane, so the line is absent entirely.
  - **Why it matters** — the tail of that line is where the MODE lives, so at 100 columns the
    preview cannot say whether the session is autopilot or standard. The SESSIONS row beside it
    still shows `[A]`, because the row HAS a shedding discipline: it never sheds the state word or
    the tier tag, and admits the age only against the room left. The head has none of that, and a
    word chopped at a border with no `…` does not even tell the reader something was lost.
  - **Fix** — give `line1` the row's treatment: a shed order from the least load-bearing end
    (cadence, then engine, then the decision count, then the waiting age), keeping the glyph, the
    state and the control owner, with `display::truncate` as the backstop so any remaining cut ends
    in `…` rather than mid-word. Needs re-measuring at 80, 100 and 120 after, because the head also
    reserves columns for the machine chip (`head.rs:48`) and that reservation is what makes 100 so
    tight.

- [ ] **src/remote/fleet.rs:1277** · `Unreachable cannot say "too large to read"`
  - **Claim** — an over-bound capture answers `Capture::Unreachable`, which on screen is
    indistinguishable from a host that is down, while the read is retried and discarded every
    `PREVIEW_TTL` for as long as the row is selected.
  - **Why it survives** — this is the SECOND clause of the old capture-bound row, and it was never
    done: a previous attempt addressed only the size and the row was deleted anyway. The size half
    is now settled and REJECTED (see `docs/decisions.md`, "a pane capture keeps the listing's
    bound"): real panes cost 0.28-1.55 bytes a cell — htop 1.08, nvim 0.82, pmtui 1.55 — so a
    realistic 1024-column, 50-row pane is ~397 KB, under 10% of the 4 MiB bound. The content that
    does reach ~36 bytes a cell is per-cell-truecolor IMAGE output (chafa-style half-block), which
    is the real motivating case and is NOT "a wide monitor".
  - **Fix** — a distinct state, not a bigger number: a `Capture::TooLarge` arm whose preview says
    the pane was too large to read, so a human can tell it from an unreachable host and from a dead
    pane. `apply_capture` must keep treating it like `Unreachable` for `gone` and the two clocks.

- [ ] **src/remote/fleet.rs:116** · `the preview map never evicts`
  - **Claim** — `previews` has no eviction: every capture for every `(host, session)` ever selected
    is retained for the life of the process. `preview()` also returns `slot.text.clone()`, a full
    String copy on EVERY call, which is every 500ms idle tick.
  - **SIZED HONESTLY, it is small.** Review's "~42 MB for ten rows" is computed at the BOUND, and
    the same review measured realistic captures at 8-16 KB — so ten visited rows is ~160 KB, and a
    hundred is ~1.6 MB. Stating the bound-sized figure as the harm is the exact error that sank the
    capture-bound change in this same review, so it is corrected here rather than repeated. This
    bites only with the per-cell-truecolor image output that also motivated the bound: a narrow
    case.
  - **Why it survives** — found by review, which checked every use of the map (fleet.rs:351, 359,
    364, 399, 468, 481, 515) and found nothing that removes an entry. Not a leak in the unbounded
    sense — it is bounded by the number of rows ever selected — but it is retention, not the
    transient cost the bound's own reasoning assumes.
  - **Fix** — evict a slot when its row leaves the listing, or keep only the selected row's text
    and let the rest fall back to a fresh fetch. Hand out `&str` rather than a clone where the
    caller only reads.

- [ ] **src/bin/pmtui/render/preview/log.rs:187** · `the render path re-parses the whole capture per frame`
  - **Claim** — `pane_window` runs `styled_lines` over the WHOLE capture, then wraps all of it, then
    windows to `tail_h`, on the UI thread, every frame.
  - **AND THE REALISTIC COST IS 31 µs.** The 26.5 ms and ~10 MB of spans review measured are for a
    9.3 MB capture, which the same review's per-cell figures say cannot arise from realistic pane
    content. So this is waste, not a stall: priority follows the 31 µs, not the 26.5 ms.
  - **Why it survives** — the wrap-before-window ORDER is required and correct (`AGENTS.md`: a
    remote pane is wrapped, not truncated, and wrapping after windowing counts source rows while
    the screen counts wrapped ones). The waste is parsing rows the window will discard.
  - **Fix** — the cheap half is sizing `-S` from `tail_h` plus scroll headroom rather than a fixed
    `PREVIEW_LINES`, which cuts the transfer AND the parse. Windowing before the wrap is NOT the
    fix and would reintroduce the bug the order exists to prevent.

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
  - **Fix** — Unknown, and not worth hunting from Linux: 80 runs cannot see it. The next useful
    measurement is on the laptop, looping each test 20 times at IDLE. If they fail there, the cause
    is the platform and the row becomes diagnosable; if they pass, the trigger is narrower than
    either load or platform alone. If it ever does fail on an idle machine: find which sweep
    overwrites `last_status` after a successful live selection, and whether the pane re-presents the
    dialog after submission. A 15s paint budget missed is the other thing to time directly rather
    than infer.

## rejected by the skeptic (5) — do not re-derive

- **None** — Cargo.toml has no [profile.release], so every shipped binary is built with lto=false, codegen-units=16 and no symbol stripping — users download binaries carrying "full debug symbols".
- **None** — Cargo.toml has no [lints] table, so warning denial lives only in the AGENTS verification command and unexpected_cfgs is never declared.
- **None** — The unclamped cadence compounds into integer overflow: `now + cadence_s as i64` at nudge.rs:177, stops.rs:280, dialog_advice.rs:322 and job.rs:511 panics in debug or wraps in release for a cadence near i64::MAX, and a value near u64::MAX truncates negative so `until` lands in the past and every 500ms sweep re-enters the drive path.
- **None** — Fix the unparseable-token ack loop by filtering `reply.refusal().is_some()` inside `message_cli::run_outbox`.
- **None** — pmd's HELP promises that usage errors exit 2, so the main parser's exit 1 for a missing value breaks a stated contract.
