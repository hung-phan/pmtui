---
id: DRAFT-1
title: >-
  .github/workflows/release.yml · build darwin/arm64 is not allocated a runner,
  and a
status: To Do
assignee: []
created_date: '2027-01-02T10:53:55Z'
labels:
  - review-finding
dependencies: []
ordinal: 4000
workflow_history:
  - at: '2027-01-02T10:53:56Z'
    status: To Do
  - at: '2027-01-02T11:36:37Z'
    from: To Do
    status: Draft
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From `docs/review-backlog.md`, "observed, not yet diagnosed".

**`.github/workflows/release.yml`** · `build darwin/arm64 is not allocated a runner, and a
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
<!-- SECTION:DESCRIPTION:END -->
