---
id: TASK-138
title: 2026-12-18 — `pmtui --version`, and a help text that matches the product
status: Done
assignee: []
created_date: '2027-01-02T11:03:16Z'
labels:
  - journal
dependencies: []
ordinal: 138000
workflow_history:
  - at: '2027-01-02T11:03:17Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/main.rs`: `--version`/`-V` prints the version; `--help` lists it
and the `session` verb, and describes `spawn` as a child job. GUIDE names the flag.

**Why** — dogfooding: `pmtui --version` was an unknown argument, and the help still described
spawn as making a Standard child session.

**Evidence** — `version_prints_the_crate_version_and_exits_zero` (both spellings, stdout, exit 0,
help lines); `spawn_cli` tests 45/45; ran `target/debug/pmtui --version` → `pmtui 0.3.30`.
Independent review: no skew detector reads `--version` (remote callers use `session`'s `command`
field; `install.sh` probes with `--help`, which must stay for older releases); fixed the two
comments in `install.sh` and `tests/install_sh_test.sh` that said `pmtui --version` exits 2.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
