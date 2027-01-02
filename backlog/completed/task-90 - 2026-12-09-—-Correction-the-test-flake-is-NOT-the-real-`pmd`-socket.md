---
id: TASK-90
title: '2026-12-09 — Correction: the test flake is NOT the real `pmd` socket'
status: Done
assignee: []
created_date: '2027-01-02T11:02:28Z'
labels:
  - journal
dependencies: []
ordinal: 90000
workflow_history:
  - at: '2027-01-02T11:02:29Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — only this journal. The entry below ("The top bar's tail was unbudgeted too")
claimed the flaky `remote_gates` and `message_cli` tests "probe the REAL `pmd` tmux socket, so they
race against whatever sessions are live on the machine", and prescribed giving them a private
socket. That is wrong on both counts, and the prescription would have had someone add isolation
that is already there.

**What is actually true** — the `socket: "pmd"` in those fixtures is the FAR host's socket string,
handed to a stub ssh script (`remote_gates::stub_ssh`); it never names a local tmux socket.
`tests::app_with` already gives every test a `FakePane` driver, a `"pm-test"` socket and a
`/nonexistent` registry path, and `stub_ssh` writes both its script and its `sent.log` inside the
test's own `tempdir`.

**What the evidence supports** — the flake is sibling interference of an unknown kind. Measured:
0 failures in 40 runs of `an_editor_goal_from_m_is_sent_before_the_dial` ALONE; roughly 1 full-suite
run in 3 fails, a different test each time; and when it fails the stub's `sent.log` is EMPTY, so
nothing was delegated at all rather than the wrong argv crossing the wire. Eliminated by evidence:
the real socket, a shared registry path, a shared stub-script path, environment mutation (this
codebase refuses `set_var` on purpose) and working-directory mutation (absent). The leading
hypothesis, NOT confirmed, is a transient process-spawn failure under parallel load — which is what
`run_delegated`'s `could not reach {host}` error path would produce. An attempt to instrument the
assertion did not reproduce it in 12 further runs, so the rate tracks machine load.

**Why this entry exists** — a wrong cause in the journal is worse than no entry, because the next
reader acts on it. Recorded rather than quietly edited, per this file's append-only rule.

**Follow-ups** — confirm or kill the spawn-failure hypothesis by capturing `app.status` at the
failing assertion, which names the error when a delegation could not run.
<!-- SECTION:FINAL_SUMMARY:END -->
