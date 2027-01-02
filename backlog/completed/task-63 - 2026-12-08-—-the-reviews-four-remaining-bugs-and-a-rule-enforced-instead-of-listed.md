---
id: TASK-63
title: >-
  2026-12-08 — the review's four remaining bugs, and a rule enforced instead of
  listed
status: Done
assignee: []
created_date: '2027-01-02T11:02:01Z'
labels:
  - journal
dependencies: []
ordinal: 63000
workflow_history:
  - at: '2027-01-02T11:02:02Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `fleet::fetch_outbox` drops a reply no ack could clear; `spawn::write_receipt`
cuts `touched` to 256 and records the real count in a new `touched_total`; the four hand-rolled
registry mutations go through `Registry::try_update`; `message_cli` and `spawn_cli` gain the
`KNOWN_FLAGS` missing-value guard. `tests/repo_contract_test.sh` now fails on any `.save(` outside
the registry module. Nine tests.

**Why** — these are the four bugs the whole-repo review confirmed that were not already in flight.
Each is written up in `docs/decisions.md` with what was rejected. Two were costing something
invisibly: an unparseable outbox token bought a blocking ssh ack every poll per host for ever, and
an oversized receipt got a finished job re-dispatched as a new child indefinitely. One was a
security-adjacent parsing defect: a swallowed flag became the text typed into another agent's pane.

**Evidence** — every fix was checked by REVERTING it and watching its own test fail, and the
receipt one is the clearest: with the bound gone the test fails on "a receipt this writer produced
must be readable", which is the defect stated as an assertion. The contract test was checked the
same way — it names the file when a site is put back. Plus `cargo fmt`, `cargo clippy -D warnings`,
the full suite, the shell contracts, `cargo audit`, and the coverage gate on the devbox oracle.

**What I changed about method, not code** — the registry rule got a grep-based contract test rather
than a fifth entry on a list of sites. Four had accumulated against an invariant that was already
written down twice; writing it down a third time was not going to be what stopped the fifth.

**A flake chased to a conclusion, and two of my own wrong calls on the way.** The parallel bin
suite failed on `takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`. I
measured 3 fails in 5 on this branch against 0 in 5 on `main` and said the flake was mine — which
was not a comparison: this branch's loop ran while the devbox oracle was using the same machine,
and `main`'s ran quiet. Quiet, this branch is 0 in 4. Inducing CPU load reproduces it on demand
(`takeover.rs:268`, `claim` returning `Ok(None)` with the lock already held), and under the SAME
load `main` fails too — on a different test, `pmd::spawn_daemon_discards_output_when_the_log_cannot
_be_opened` ("spawned daemon stub did not exit"). So the suite has load-sensitive tests on both
trees and this branch is not special. NOT FIXED, deliberately: it is pre-existing and orthogonal to
these five fixes. The recipe is eight spinning shells plus `cargo test --bin pmtui`.

**Worth knowing about the gate itself** — this failure mode is invisible to CI. The `tests` job runs
`coverage_test.sh`, which is SERIAL, so a plain parallel `cargo test` is exercised only on a
developer's machine, where `AGENTS.md`'s required-verification list does ask for it.

**Follow-ups** — the review confirmed 24 findings and these five were the bugs; the other 19 are
risks, quality and nits, still open and listed in its own output. Its stated gaps stand: it ran no
tests, used no real tmux and no coverage run, `app/` yielded 2 findings over 24 files which may
mean a shallow pass, and test code was not reviewed at all.

---
<!-- SECTION:FINAL_SUMMARY:END -->
