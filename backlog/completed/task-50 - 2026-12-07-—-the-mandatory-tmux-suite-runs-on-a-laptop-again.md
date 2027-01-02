---
id: TASK-50
title: 2026-12-07 — the mandatory tmux suite runs on a laptop again
status: Done
assignee: []
created_date: '2027-01-02T11:01:48Z'
labels:
  - journal
dependencies: []
ordinal: 50000
workflow_history:
  - at: '2027-01-02T11:01:49Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — thirteen of the ignored acceptance tests failed on macOS, all of them on `main`
as well as on this branch, and none for a product reason. Nine were reported as a codex cluster and
asked about as "the submit proof may be broken". It is not. Every one was the fixture.

**The stub codex could not start.** Six `send_keys` tests did `fs::copy("/bin/sh", ".../codex")`.
macOS SIGKILLs that: the copy still identifies as `com.apple.sh` but no longer sits at a protected
path, so AMFI refuses it (measured — `rc=137`, no output, for `/bin/sh`, `/bin/bash` and `/bin/zsh`
alike). The copy exists because `send_keys` picks its codex arm from `pane_current_command`, the
pane's real process name. A shebang script and a symlink both run but report `bash` on macOS, where
`/bin/sh` IS bash (measured under tmux) — so the codex arm is silently skipped either way and the
tests fail DIFFERENTLY rather than pass. The stub is now
one line of C compiled to the name `codex`, which reports `codex`.

**Then two still failed, on a tty limit.** The paste-buffer fixtures send 1000–2400 bytes, and a
tty in canonical mode never delivers a line past `MAX_CANON` — 1024 on macOS. Measured directly in
a pane: 900 bytes read back as 900, 1200 bytes never read at all. The stub sets `~ICANON` now,
which is what the real codex TUI does anyway.

**Two more need Linux `/proc`, and the product says so.** `codex_session_id` reads the pane
process's open rollout through `/proc/<pid>/fd` and bails with "exact Codex session discovery
requires Linux /proc", so a fork's promotion and a restart onto the same rollout cannot pass
elsewhere. They skip with that reason.

**The one I filed with them was not a codex case at all, and review caught that it did not need to
skip.** `nonblocking_checkpoint` launches a plain `sh` stub and calls `codex_session_id` nowhere;
its CLAUDE arm failed too. It needs `/proc` only inside its own FIXTURE, for the process start time
in a `pid:<pid>@start:<…>` handle — and the product asks that field for nothing but a nonzero
integer, while macOS can supply the real value via `ps -o lstart=` and `date -j -f`. The stub is
portable now and the test RUNS here, both arms, in 11s. The only thing it truly cannot do without
is a `timeout` that reports 124, which stock macOS lacks, so the probe RUNS one rather than looking
for the name — `command -v` also finds a shell function and a BSD namesake.

**And the last three were each a different platform assumption.**
- `driver`'s launch-budget test wants a working directory about 3 KiB deep. `PATH_MAX` is 4096 on
  Linux and 1024 on macOS, so `create_dir_all` fails with ENAMETOOLONG far short of it. Shrinking
  the path would leave the test's own name untrue, so it PROBES the filesystem and says it cannot
  run here. The probe asks the question rather than testing the OS name.
- `needy_notify` invoked `script -q -f -c CMD FILE`, the util-linux form. BSD `script` is
  `script -q FILE CMD...` with no `-c`, so nothing started and the failure blamed the dashboard for
  never drawing. It picks the form by platform now. **And it needs BSD's `-F`**, which the first
  version of this claimed it did not: measured, a child writing 4000 bytes left the typescript at
  0 and 8000 left it at 4096, with `man script` giving a default flush interval of 30 seconds — so
  the assertion that COUNTS OSC sequences could have had a second one hidden in up to 4095
  withheld bytes, which is the edge-triggered regression the test exists to catch. With `-F` the
  test also went from 17s to 1.2s.
- `settings_update` was CORRECT and merely cut off. The status line shares one row with the keybar,
  and macOS's temp prefix is 48 characters where Linux's is 5, so `no installer at …` was truncated
  before the `agent-manager/install.sh` the assertion reads. The test uses a short data home now.

**Evidence** — against 57 passed / 13 failed before, every one of the 13 now passes or skips with a
reason: 73 pass, 0 fail. Two whole tests skip here — the codex restart and the launch-budget depth
— plus the codex ARM of the two fork tests, each naming what is missing. Each fix was verified by running that test alone, and the
codex six went 0 → 2 → 4 → 6 as the two distinct causes were found, which is what made the second
one visible at all.

**An independent review then found eleven things, four of them changes to make.** The `-F` flush
above; `nonblocking_checkpoint` skipping when it could run; a `/proc` claim in `docs/decisions.md`
that was true of two tests and not the third; `argv[2]` read without an `argc` guard (UB, though no
call site reaches it); `cc` as a new hard FAILURE where every sibling gap skips; and the two
`_submitted_once` fixtures having no readiness gate at all — which matters more after this change,
because a compiled stub starts later than the copied shell, and "exactly one Enter" is satisfied by
a stub that has not read yet. It also verified the two claims I most wanted falsified and could
not: the stub really does make tmux report `codex` rather than `sh` or `cc`, and raw mode does NOT
let any fixture's `read` return without the product's submitting Enter (`read -r` still terminates
only on `\n`), so none of the six passes for the wrong reason.

**Two tests remain flaky under full-suite load, and neither is from this work.**
`job_scheduler::supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` failed once in
three runs on `main` and passed three of three on this branch — I first read a single run of each
as "my change broke it", which it is not. `autopilot_dial::autopilot_off_stops_the_nudges_without_
killing_the_session` passes alone in 76s. A mandatory gate that is intermittently red is worth its
own change; it is not this one.

**What this says about the gate** — AGENTS.md calls the ignored suite mandatory and warns that its
coverage numbers are CI's rather than a laptop's. Its PASS/FAIL was not portable either, and a
suite that is 13 red for structural reasons cannot tell anyone that a change broke something. The
skips are deliberate and each one names what is missing.
<!-- SECTION:FINAL_SUMMARY:END -->
