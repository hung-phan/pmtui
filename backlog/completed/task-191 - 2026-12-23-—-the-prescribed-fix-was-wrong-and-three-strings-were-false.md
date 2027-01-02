---
id: TASK-191
title: 2026-12-23 — the prescribed fix was wrong, and three strings were false
status: Done
assignee: []
created_date: '2027-01-02T11:04:10Z'
labels:
  - journal
dependencies: []
ordinal: 191000
workflow_history:
  - at: '2027-01-02T11:04:11Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/job_engine/supervisor.rs` gains `reap_consult`, which centralises the four
consult `terminate` calls, keeps `Killed::Unconfirmed` NONBLOCKING, and logs one terse line so a
leaked `pmsup-*` pane is attributable. Three operator-facing strings are corrected: "no answer
**collected** within {N}s", "the deadline was extended once for an attached human and still expired
after {N}s", and "the consult recorded no usable exit code".

**Why** — `docs/review-backlog.md` prescribed guarding those four sites against `Unconfirmed`. None
of them acts ON the kill: each holds its own evidence and terminates as cleanup afterwards, so the
guard would only make the decider refuse more often. The row's reads were right and its prescription
was a regression.

**Evidence** — `pmtui-codex` ran the cases in a scratch copy of the scheduler rather than reading
them. A valid nonce-bearing verdict with exit 0, written before the clock passed the deadline, still
recorded "no answer within 210s" and still counted streak 1 — the deadline runs before `observe`, so
it only ever proved pmd did not COLLECT an answer. An attach at +10 with a detach at +11, left to
expire, told that human they had been attached for longer than 210s. And `Observation::Orphaned`
covers a corrupt done-signal on a LIVE session (`tmux/driver.rs`), so "the session died" was
unsupportable. 60 supervisor tests pass;
`an_unconfirmed_reap_does_not_change_what_a_timed_out_consult_records` fails when `reap_consult` is
mutated to refuse on `Unconfirmed`, which is the backlog's own prescription.

**My second wrong turn in the same row.** Having rejected the guard, I proposed exempting
`Unconfirmed` from the no-result streak, on the theory that an unreachable socket latches the decider
off in three consults — and wrote a test asserting it. Both halves were wrong: `advice_failed` is the
consult-DELIVERY circuit breaker and a transport fault is what it exists to count, a kill can fail
after a genuine no-result or a successful exit with nothing here to separate them, and
`ensure_session` runs first and treats an unreachable worker as absent, so a lost socket latches on a
failed SPAWN rather than needing three timeouts. The test was deleted rather than retitled.

Also closed a STALE row in the same pass: "a remote peer named, not its id" was fixed by #229
(`a_cross_host_name_is_refused_with_the_id_and_spends_no_hop`) and nobody deleted it.

**Follow-ups** — the leaked-pane bound on an unreachable socket is still only the consult's shell
`timeout`; nothing reclaims such a pane. Backlog 26 -> 24.

---
<!-- SECTION:FINAL_SUMMARY:END -->
