---
id: TASK-75
title: '2026-12-09 — two clocks tightened: one in the product, one in a test'
status: Done
assignee: []
created_date: '2027-01-02T11:02:13Z'
labels:
  - journal
dependencies: []
ordinal: 75000
workflow_history:
  - at: '2027-01-02T11:02:14Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `batch()` carries `ServerAliveInterval`/`ServerAliveCountMax`, so every ssh form
built from it is bounded against a half-open channel rather than only the long-lived `serve`, which
loses its splice and the `saturating_sub(3)` index arithmetic with it.
`armed_drain_keeps_waiting_through_a_slow_daemon_boot` drives the probe cache with
`expire_daemon_cache` instead of looping 20 drains and hoping they fit inside a 3s TTL.

**Why** — two rows from this session's own reviews and runs. `ConnectTimeout` bounds the handshake
and nothing after it, and the cost of a wedged poll thread is not one answer: that host's rows
freeze `stale`, its outbox collection stops, and the serve channel stops with it, for the life of
the process. The test, meanwhile, was the defect it existed to rule out — its own comment says the
behaviour it guards exists so an honest give-up does not "become its own false alarm on a loaded
machine".

**Evidence** — `build --locked`, `fmt --check`, `clippy --all-targets -D warnings`, and the lib,
bin and integration suites green. The test rewrite is red on revert (disarming at streak 2 fails
it) and now covers every streak below the bound rather than only the first. Two argv-exactness
tests caught the keepalive change and were updated with the reason, which is the behaviour those
tests exist for.

**What review then corrected, and it inverted the reasoning** — `ServerAliveInterval` lives in the
ssh client's TRANSPORT loop, and a multiplexed slave has no transport: it proxies descriptors over
the control socket. So the option is the MASTER's alone. That means the pair on `serve_argv` was
DEAD CONFIGURATION — the poll lists before it tends the channel, so `serve` is essentially never
the connection that becomes the master — and it means my first cut, which put the pair on
`batch()`, left a real hole: `attach_argv` and `update_argv` carry `multiplex` without it, so
either can become a keepalive-less master, and `ControlPersist` counts time with no client
connections, which a 2s poll renews indefinitely. One such master would govern every one-shot slave
for the life of the dashboard. "Not on a poll thread" was the wrong criterion; "can this form
create the master" is the right one. The pair is in `multiplex()` now, asserted in the SAME
eleven-form loop as the multiplexing options so the two lists cannot drift. The trade-off I had
recorded — a dropped attach versus a wedged terminal — was illusory: that attach is normally a
slave on the poll's master and already dies when its keepalive fires.

**And review measured a hole in my own test.** `2..DAEMON_DOWN_DISARM_SAMPLES` is an EMPTY range
for any bound of 2 or less, so lowering the CONSTANT skipped the whole body and left one assertion
standing — with the bound halved the entire 1507-test bin suite was green, because every sibling
test derives its expectations from the constant too. A `ran` counter makes that a failure, and a
new test pins the tuned number against the duration its own doc names.

**What is deliberately NOT done** — the keepalive does not bound a far command that is alive and
silent: sshd answers it. Only a real deadline closes that half, and it needs its own design answer
— a watchdog that kills by pid cannot tell a reaped child from a reused pid, which the worker
protocol forbids outright. The row stays open saying so.

**And the hard floor stopped being broken by characters nobody can see.** `segments` drops the
soft hyphen, the zero-width spaces and joiners, the bidi marks and overrides, the word joiner and
the BOM before splitting. None is alphanumeric, so each one used to SPLIT a token: a zero-width
space inside `password` gave `pass` + `word` and a floor that matches a segment exactly saw
neither. That is the one gap in its ASCII-only matching that ASCII text can reach. Red on revert.
Stripping GLUES, so a zero-width space inside `dropdown` still does not manufacture `drop`. NFKC
folding — which would also catch homoglyph and full-width spellings — is REJECTED for now and the
reason is recorded: a marker in another script can never match an ASCII list whatever the splitter
does.

**And the hard floor stopped being broken by characters nobody can see.** `segments` drops the
soft hyphen, the zero-width spaces and joiners, the bidi marks and overrides, the word joiner and
the BOM before splitting. None is alphanumeric, so each one used to SPLIT a token: a zero-width
space inside `password` gave `pass` + `word` and a floor that matches a segment exactly saw
neither. That is the one gap in its ASCII-only matching that ASCII text can reach. Red on revert.
Stripping GLUES, so a zero-width space inside `dropdown` still does not manufacture `drop`. NFKC
folding — which would also catch homoglyph and full-width spellings — is REJECTED for now and the
reason is recorded: a marker in another script can never match an ASCII list whatever the splitter
does.

**Follow-ups** — 6 rows. Also corrected a false claim this session put in the docs: pmtui's parser
does NOT share pmd's exit-code split — all four of its usage errors already exit 2 and print the
usage document. Measured, not reasoned.

---
<!-- SECTION:FINAL_SUMMARY:END -->
