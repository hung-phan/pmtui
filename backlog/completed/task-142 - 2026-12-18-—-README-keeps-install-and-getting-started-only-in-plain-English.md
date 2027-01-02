---
id: TASK-142
title: 2026-12-18 — README keeps install and getting started only, in plain English
status: Done
assignee: []
created_date: '2027-01-02T11:03:20Z'
labels:
  - journal
dependencies: []
ordinal: 142000
workflow_history:
  - at: '2027-01-02T11:03:21Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `README.md` is rewritten in ASD-STE100-style English and keeps only what it owns:
what pmtui is, install, skills, the 0.3.32 upgrade note, uninstall, getting started, links and the
check list. The rest moved: what a session is, the key table, the skills, remote-host setup, the
control-socket exception and the tips to `docs/GUIDE.md`, and the `Tasks.png` screenshot to its
TASKS section. The benchmark engine variable, `scripts/link-release.sh` and the original design
link moved to `AGENTS.md`. GUIDE's link to the removed README spawn section now points at its own
skills section. GUIDE's "Five run at once" now says sixteen, as `spawn::MAX_LIVE_CHILDREN` does, and
`docs/SPEC.md` §3 drops "At most five rows MAY name one parent", a limit §4 says was removed.

**Why** — the README had 3779 words and repeated GUIDE, often out of date: it said `v`, `g` and `i`
refuse on a remote row, but the code delegates them, and only `e` and `w` refuse.

**Evidence** — README 3779 to about 890 words (`wc -w`). `ste-lint.py README.md` 0 violations. Commands and flags
checked against `install.sh`, `pmtui --help`, `pmd --help` and `src/`. `bash
tests/repo_contract_test.sh` ok. `cargo test --lib` 1352 passed, 0 failed. The full matrix was not
run, because no code changed.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
