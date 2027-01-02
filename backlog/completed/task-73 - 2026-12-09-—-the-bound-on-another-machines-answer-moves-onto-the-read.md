---
id: TASK-73
title: 2026-12-09 — the bound on another machine's answer moves onto the read
status: Done
assignee: []
created_date: '2027-01-02T11:02:11Z'
labels:
  - journal
dependencies: []
ordinal: 73000
workflow_history:
  - at: '2027-01-02T11:02:12Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/remote/fleet.rs`: one `run_bounded` replaces `Command::output()` in all
five one-shot ssh commands (the listing, the pane set, the capture, the ack, the outbox). It
spawns the child, reads at most N bytes of stdout, and KILLS it over the bound; `Err` maps onto
the "could not be asked" each caller already had, so the listing keeps the host's rows, the pane
set answers `None` and the capture answers `Unreachable`. `src/advise/preflight.rs`: `segments`
gains the ACRONYM-to-Word boundary its own comment had claimed, so `AWSCredentials` yields a
`Credentials` segment for the hard floor to match.

**Why** — two `risk` rows off `docs/review-backlog.md`. `output()` reads until EOF, so the size
of every answer was the far side's to choose; the length tests that followed it ran once the
whole document was on this heap, bounding the serde parse and nothing else — including the one
whose doc claimed "a planted directory cannot be read into memory in full". The splitter's
comment claimed a boundary that was never implemented, so a marker inside an acronym run was
invisible to the only lexical guard a native terminal dialog has.

**What two independent reviews then found, and what it cost** — the first cut of BOTH fixes was
wrong, and one was net worse than no change:

- The acronym boundary cannot tell a marker's own last letter from the first letter of a following
  word, so it cut `PERMISSIONs` to `PERMISSIO` + `Ns` and the floor STOPPED seeing `permissions` —
  along with `TOKENs`, `SECRETs`, `MIGRATIONs`, `PUSHed`, `MERGEd`, `DEPLOYed` and
  `ADMINistrator`, every caps-spelled inflection the marker list deliberately enumerates. Measured
  over ~70 inputs against a replica of the real function; I reproduced all of it before fixing. A
  token that SPLIT is now emitted whole as well, which restores every one and can only add a hit.
- A captured stderr pipe needs a reader thread, and that thread can only end at EOF — which is not
  ours to guarantee, because `kill` reaches the direct child only. Review measured a `join` waiting
  **20.2s** on a backgrounded grandchild. Everything but the listing now runs with
  `Stdio::null()`, so there is no pipe and nothing to join.
- `short_error` reads the LAST non-empty line, so a `take(STDERR_MAX)` kept exactly the wrong end:
  past the bound the host row showed `noisy-banner-lin`, a fragment from the middle of the stream,
  with ssh's real reason discarded. The reader keeps the TAIL now, and reads to EOF so a
  chatty-but-working far side is not SIGPIPE'd mid-answer.
- Three more unbounded `.output()` reads sat OUTSIDE `fleet.rs`, in `app/remote_ops.rs`, and the
  worst-placed instance of the whole defect was among them: `--audit` is fetched on the KEYPRESS,
  so the far side could choose how much of the UI thread's heap to take. They share the bound
  through `run_delegated` now.
- My own test fixtures were flaky: `yes x | head -c N` takes its exit status from `head`, so a
  `yes` that fails to fork yields zero bytes AND exit 0 — which `fetch_document` reads as a short
  successful answer. Review hit that once under the full suite. The fixtures are single-process.

**Evidence** — `cargo build --locked`, `cargo fmt --all --check`, `cargo clippy --all-targets -D
warnings`, and 2883 tests across 7 suites, all green. Every fix red on revert, and two of them are
MEASUREMENTS rather than assertions: with `output()` restored a stub that writes past the bound and
then blocks held the call **30.3s**, and with the head-keeping stderr bound restored the noisy-host
test fails on the reason it prints. Both are now pinned by tests that assert elapsed time or the
reason's own words, so a regression is a failure and not a hang.

**What this change does NOT do** — it bounds SIZE, not TIME. A far side that writes under the bound
and holds the pipe open wedges the caller exactly as `output()` did (review measured 8.25s), and
`batch()` has no `ServerAliveInterval` to tear down a half-open channel. That wedge is older than
this change; the entry in `docs/decisions.md` originally implied it was fixed and has been
narrowed. A deadline needs its own design: a pid watchdog cannot tell a reaped child from a reused
pid, which the worker protocol forbids outright.

**Follow-ups** — 12 backlog rows: 4 quality, 3 nit, and 5 recorded here for the first time (the
missing time bound, the floor's ASCII-only folding and its zero-width hole, a marker wrapped across
two pane rows, a legitimate capture over the bound, and the integration flake). The local coverage
gate still cannot run on this laptop (`failed to find llvm-tools-preview`), so CI's `tests` job is
the authority on the per-file 95% bar.

---
<!-- SECTION:FINAL_SUMMARY:END -->
