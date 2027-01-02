---
id: TASK-141
title: 2026-12-18 — the skills install takes every published skill
status: Done
assignee: []
created_date: '2027-01-02T11:03:19Z'
labels:
  - journal
dependencies: []
ordinal: 141000
workflow_history:
  - at: '2027-01-02T11:03:20Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `install.sh`, `skills::INSTALL_COMMAND` and README drop the `--skill` list;
`--uninstall`'s remove command still names the four skills.

**Why** — the user pointed out the list is unneeded: internal skills are hidden by the CLI.

**Evidence** — `--list` against the v0.4.0 tag found exactly 4 skills; `cargo test --lib skills`
34/34, `tests/install_sh_test.sh` ok.

**Follow-ups** — none.
<!-- SECTION:FINAL_SUMMARY:END -->
