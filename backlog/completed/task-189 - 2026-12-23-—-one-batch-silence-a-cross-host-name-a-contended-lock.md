---
id: TASK-189
title: '2026-12-23 — one batch: silence, a cross-host name, a contended lock'
status: Done
assignee: []
created_date: '2027-01-02T11:04:08Z'
labels:
  - journal
dependencies: []
ordinal: 189000
workflow_history:
  - at: '2027-01-02T11:04:09Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Four changes in one PR rather than four. The per-SITE investigation still earned its keep — three of
today's rows turned out not to need the fix they prescribed — but the per-PR shipping did not, and
five gate cycles went where one would have done. Human called that out.

**1. `tmux::observe` — silence is not an orphan.** Swaps `is_alive` for `observe_server`, compares
the identity the launch recorded, and adds `Observation::CannotObserveYet`, which
`supervisor.rs:658` retries in the same arm as `Running`. Traced by `pmtui-codex`: `has-session`
answers `Ok(false)` for an unreachable socket and a finished session alike, so a decider consult was
abandoned before its deadline and counted toward the three failures that latch the decider off.

**2. A cross-host name is refused with the id, and spends no hop.** Measured from the laptop pmtui
against `36b7112`: `--to pmtui-claude@<host>` answered "is gone from the list" for a LIVE peer, and
the refusal advanced the sender's hop count. One change above the hop ledger closes both.

**3. A contended lock is not a live owner.** `daemonctl` and `takeover::claim` now retry, as `pmd`
already did on the same path. Filed as two test flakes; it was a production hazard —
`ensure_daemon` could report "belongs to another registry" and start no daemon.

**4. `PM_TEST_TRACE: 1` in CI's real-tmux step, and the codex probe prints its exit status.** Both
turn on diagnosis that already existed. The probe row asked for stderr, which was never missing;
the gap was HOW the child died, and `status` renders `signal: 9` versus `exit status: 101`.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1734 + 1394 +
38 + 19, 0 failed. Mutations: three on `observe`, each caught by a named test.

**5. `HoldReason::Draft`.** An idle pane holding the human's own unsent text was reported to that
human as "agent working". Now "your unsent draft" — at all THREE hold sites, not just the nudge path,
and never for a dialog or a streaming agent. `pmtui-codex` found both of those after the first cut,
and `tmux::styled_activity` is deleted: discarding the styled frame was its only job and that was the
bug.

**6. The multi-choice stub stops drawing its dialog once answered.** Its caveat — that this could
turn the flaky test permanently red — was MEASURED, not deferred: 6 of 6 passes on the single test.

**7. Backlog hygiene.** The two `takeover.rs:268` rows were one finding; merged. Both its prescribed
fixes were wrong, and so was my own earlier correction to the `pmd.rs:744` row, which stopped one
step short of the inherited-descriptor mechanism. Section count corrected 29 -> 25.

**8. Two failure messages now print evidence from the moment that failed.** `autopilot_dial`'s early
assertions printed `off_pane`, captured after an unconditional 35-second sleep that only runs when
those assertions already passed — so a CI failure was diagnosed against a pane that could not speak
to it. `ui_gallery::await_pane` polled every 100 ms and discarded every capture, then took one fresh
one after failing, so it could not tell "never rendered" from "rendered, then scrolled". It now
reports every distinct pane it saw.

**Follow-ups** — none held back. An earlier draft of this entry deferred items 5 and 6; the human
asked why, and neither reason survived the question: one was a caveat I could measure in ten
minutes, the other was already covered by the gate cycle this PR pays for anyway.
<!-- SECTION:FINAL_SUMMARY:END -->
