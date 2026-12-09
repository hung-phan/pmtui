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

## observed, not yet diagnosed (7)

- [ ] **src/bin/pmtui/tests/pmd.rs:608** · `a test races a wall-clock TTL it does not control`
  - **Claim** — `armed_drain_keeps_waiting_through_a_slow_daemon_boot` loops 20 `drain_armed_first_chat()`
    calls and asserts `daemon_down_streak == 1`, i.e. that all 20 landed inside ONE probe TTL. It has
    no control over how long 20 drains take, so under load the TTL expires mid-loop, a second probe
    runs, the streak reaches 2 and the test fails. Observed once here: 1506 passed / 1 failed while
    the ignored integration suite and a review agent were running; it passes alone in 0.40s.
  - **Why it survives** — the test's OWN comment says the behaviour it guards exists so an honest
    give-up does not "become its own false alarm on a loaded machine" — and the test is that false
    alarm. Nothing in it injects or freezes a clock; it races the real one. Not caused by the pmd
    argument-parsing change in the same batch: that touches `next()`/`parse_args` and this test never
    parses an argument (checked).
  - **Fix** — Assert the CACHE rather than the elapsed-time consequence: drive the probe through an
    injectable clock, or assert that exactly one probe was issued by counting probes instead of
    inferring it from the streak. A loop count tuned to fit a real TTL is the thing to remove, not to
    retune.

- [ ] **tests/integration/ui_gallery.rs:341** · `a developer gallery passes in the matrix and fails alone`
  - **Claim** — `scripts/pmtui-dogfood.sh --sizes 100x28` fails "the Session view after switching never
    rendered at 100x28", and the captured pane shows the session list scrolled PAST its
    `THIS MACHINE (n)` header, first visible line a state line. The SAME size passes inside the
    default three-size matrix, in the full ignored run.
  - **Why it survives** — not diagnosed. Running one size alone differs from running it third in a
    matrix, which points at state the gallery carries between sizes, or at a wait that the earlier
    sizes happen to satisfy. I did NOT establish which, and I did not re-run main at a single size to
    attribute it — note that an earlier measurement in this session found `origin/main` failing a
    `ui_gallery` assertion too, but main has moved twice since and I have not repeated it.
  - **Fix** — Unknown. First establish whether a single-size run fails on an UNMODIFIED main; only
    then look for the carried state. The test is `#[ignore]` and part of the mandatory suite, so a
    real failure here would show in CI's `real-tmux` job — which is green on the commit this branched
    from, which is itself evidence the matrix path is sound.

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
  - **Fix** — The cheap half is one more `-o ServerAliveInterval` on `batch()`, which closes the
    half-open case and nothing else. A connected-but-silent far command needs a real deadline, and
    that is a design question with its own answer required: a watchdog that kills by pid cannot
    tell a reaped child from a reused pid, and a non-blocking read loop has to decide what a
    timeout MEANS to `pane_gone`. Do not add a deadline without answering that.

- [ ] **src/advise/preflight.rs:128** · `the hard floor is ASCII-only and says so nowhere a caller reads`
  - **Claim** — `segments` splits with `char::is_alphanumeric` but decides boundaries with
    `is_ascii_uppercase`/`is_ascii_lowercase`, and `hard_floor_hit` folds case with
    `to_ascii_lowercase`. So a non-ASCII capital glues a token (`ÖPassword` stays whole and misses
    `password`), a homoglyph or full-width spelling can never match (`раssword` with Cyrillic
    letters, `ＰＡＳＳＷＯＲＤ`), and a zero-width or soft-hyphen character INSIDE a marker splits it
    (`pass\u{200b}word` → `pass`,`word` → no hit). All measured by review.
  - **Why it survives** — `HARD_FLOOR_MARKERS` is ASCII English, so a marker written in another
    script could never match whatever the splitter did; the ASCII guards are consistent with the
    list rather than at odds with it. The real gap is the ZERO-WIDTH case, which hides an ASCII
    marker from an ASCII list. The rustdoc now states the ASCII property, so this row is about
    whether to CLOSE the zero-width hole, not about documenting it.
  - **Fix** — Strip default-ignorable code points (`\u{200b}`-`\u{200d}`, `\u{00ad}`, `\u{feff}`)
    before splitting. Decide separately whether NFKC-folding the text is wanted; it would catch the
    homoglyph spellings and is a larger behaviour change than this floor has evidence for.

- [ ] **src/tmux/dialog.rs:203** · `a marker wrapped across two pane rows is invisible by construction`
  - **Claim** — `classify_dialog` takes the question as ONE trimmed capture line, so a marker that
    the far pane wrapped (`del` / `ete`) can never be seen by the floor. Review calls this the
    largest real-world miss.
  - **Why it survives** — it is structural: the floor reads fields, and the fields are built per
    line. Not fixable inside `segments`.
  - **Fix** — Unknown, and possibly not worth it. Un-wrapping a pane's own soft wraps needs the
    far pane's width, which the dashboard does not have for a remote row. Record the limit rather
    than pretend the floor is line-independent.

- [ ] **src/remote/fleet.rs:1168** · `a legitimate capture can exceed the bound (marginal)`
  - **Claim** — `capture` passes `SSH_ANSWER_MAX` (4 MiB) for `capture-pane -p -e -S -200`. `-e`
    emits an SGR run per attribute CHANGE, so a per-cell truecolor pane costs roughly 38 bytes a
    cell and 200 rows by ~550 columns passes 4 MiB. Over it the row answers `Unreachable` for ever
    while re-reading and discarding 4 MiB every `PREVIEW_TTL` for as long as it is selected.
  - **Why it survives** — reasoned by review, not measured. It needs a very wide far pane running a
    per-cell-truecolor renderer, and a far pane is normally fitted by its OWN dashboard.
  - **Fix** — If it is ever seen: size the capture bound from `PREVIEW_LINES` and a per-cell worst
    case rather than sharing the listing's number, and say on the row that the pane was too large
    to read rather than leaving it indistinguishable from unreachable.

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
  - **Fix** — Unknown, and not worth hunting until it fails on an idle machine. If it does: find
    which sweep overwrites `last_status` after a successful live selection, and whether the pane
    re-presents the dialog after submission. A 15s paint budget missed is the other thing to time
    directly rather than infer.

## rejected by the skeptic (5) — do not re-derive

- **None** — Cargo.toml has no [profile.release], so every shipped binary is built with lto=false, codegen-units=16 and no symbol stripping — users download binaries carrying "full debug symbols".
- **None** — Cargo.toml has no [lints] table, so warning denial lives only in the AGENTS verification command and unexpected_cfgs is never declared.
- **None** — The unclamped cadence compounds into integer overflow: `now + cadence_s as i64` at nudge.rs:177, stops.rs:280, dialog_advice.rs:322 and job.rs:511 panics in debug or wraps in release for a cadence near i64::MAX, and a value near u64::MAX truncates negative so `until` lands in the past and every 500ms sweep re-enters the drive path.
- **None** — Fix the unparseable-token ack loop by filtering `reply.refusal().is_some()` inside `message_cli::run_outbox`.
- **None** — pmd's HELP promises that usage errors exit 2, so the main parser's exit 1 for a missing value breaks a stated contract.
