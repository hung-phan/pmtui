---
id: DRAFT-5
title: >-
  tests/integration/job_scheduler.rs · flake observed under the full serial
  suite, WITH its
status: To Do
assignee: []
created_date: '2027-01-02T11:06:05Z'
labels:
  - review-finding
dependencies: []
ordinal: 304000
workflow_history:
  - at: '2027-01-02T11:06:06Z'
    status: To Do
  - at: '2027-01-02T11:37:30Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "observed, not yet diagnosed".

**tests/integration/job_scheduler.rs** · `flake observed under the full serial suite, WITH its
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
<!-- SECTION:DESCRIPTION:END -->
