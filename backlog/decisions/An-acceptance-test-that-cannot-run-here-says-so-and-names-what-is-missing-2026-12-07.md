---
id: decision-111
title: >-
  An acceptance test that cannot run here says so, and names what is missing
  (2026-12-07)
date: '2027-01-02T10:56:01Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Agent-to-agent messaging" group in `docs/decisions.md`.

- **Decision** — a tmux acceptance test whose PREMISE the platform cannot satisfy skips with the
  reason, through a probe in `tests/integration/probe.rs`. It does not fail, and it does not
  quietly weaken its own premise to go green. `codex_identity_available`, `linux_proc_available`
  and `deep_paths_available` are the three; the last PROBES the filesystem rather than testing the
  OS name, because the question is whether a path of a few kilobytes can be created.
- **Evidence** — the ignored suite read 57 passed / 13 failed on macOS, identically on `main`, and
  not one failure was a product defect. Nine were reported as a codex cluster and investigated as
  "the submit proof may be broken"; the cause was `fs::copy("/bin/sh", ".../codex")`, which macOS
  SIGKILLs because the copy still identifies as `com.apple.sh` outside a protected path. AGENTS.md
  calls this suite mandatory, and a suite that is structurally 13 red cannot report a regression.
- **THE COPY WAS NOT INCIDENTAL.** `send_keys` chooses its codex arm from `pane_current_command`,
  the pane's real process name, so the stub must BE a binary called `codex`. A shebang script runs
  and reports `sh`; a symlink runs and reports `bash`. Both make the tests fail DIFFERENTLY rather
  than pass, which is why the first fix moved six failures to four rather than to none. The stub is
  one line of C compiled to that name. (Both report `bash` on macOS, where `/bin/sh` IS bash —
  measured under tmux; the earlier wording said `sh` for the script case.)
- **AND IT MUST PUT THE TTY IN RAW MODE,** like the TUI it stands in for. A canonical-mode tty
  delivers a line only under `MAX_CANON` — 1024 bytes on macOS — and the paste-buffer fixtures send
  1000–2400 bytes precisely because the payload is too big to send as keys. Measured in a pane: 900
  bytes read back as 900, 1200 bytes never read at all.
- **Rejected: making the TWO codex-identity tests pass on macOS.** Codex identity is read from
  `/proc/<pid>/fd` and the product says so in source. A macOS implementation is a FEATURE, not a
  test fix, and writing one to turn a test green would be the tail wagging the dog.
- **THE THIRD ONE WAS NOT A `/proc` CASE AT ALL,** and the first draft of this entry said it was.
  `nonblocking_checkpoint` launches a plain `sh` stub, calls `codex_session_id` nowhere, and needs
  `/proc` only inside its own FIXTURE, to read a process start time for a `pid:<pid>@start:<…>`
  handle. The product asks that field for nothing but a nonzero integer
  (`validate_activity_handle`), and macOS can supply the real value through
  `ps -o lstart=` plus `date -j -f`. So the stub is portable now and the test RUNS here; the one
  thing it cannot do without is a `timeout` that reports 124, which stock macOS lacks and the
  probe therefore asks for by RUNNING it rather than looking for the name.
- **Rejected: shrinking the launch-budget test's working directory** to fit a 1024-byte `PATH_MAX`.
  The test measures the tmux command budget from a production-shaped deep path; a shallow one keeps
  the name and loses the meaning.
- **One of the three was mis-attributed by me**, and the lesson is worth keeping: a test named
  `..._for_claude_and_codex` failed in its CLAUDE arm, on a `/proc`-derived activity handle, and I
  filed it under the codex cluster because of its name. Read the arm, not the title.
- **Consequence** — 73 of 73 pass or skip. The three `/proc` tests and the depth test run on CI,
  which is Linux, and announce themselves on a laptop. `settings_update` needed no skip at all: it
  was correct and merely truncated, because the status line shares a row with the keybar and
  macOS's temp prefix is 48 characters where Linux's is 5.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

