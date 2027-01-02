---
id: TASK-234
title: 2026-12-30 — call the project pmtui where a person reads it
status: Done
assignee: []
created_date: '2027-01-02T11:04:54Z'
labels:
  - journal
dependencies: []
ordinal: 234000
workflow_history:
  - at: '2027-01-02T11:04:55Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — the titles of `docs/SPEC.md`, `docs/DESIGN.md` and `docs/INTERFACES.md`,
`AGENTS.md`, `SPEC.md`'s opening prose, both shipped skills' descriptions and headings, the crate
doc, `pmtui --help`'s banner, and `install.sh`'s banner, usage line, launcher comment and uninstall
text.

**Why** — the repository is `hung-phan/pmtui` and `install.sh` already knew it; 160 files did not.

**Evidence** — the 160 files sort into four categories and only one is prose. `install.sh`'s `APP`,
the runtime lock and ssh-control directories, the release asset name and the crate name are all
unchanged, each for a reason in the decision entry. `cargo test` 1917 bin + 1489 lib, clippy clean,
`install_sh_test.sh` and `repo_contract_test.sh` ok, coverage and the real-tmux leg re-run because
the rule is to run every gate even for a change that touches no source file. The shipped-skill
plain-language lint passes, which is the gate a SKILL.md edit can fail.

**Follow-ups** — one new backlog row: moving `APP`, the paths and the asset name needs a migration
release that publishes both names and reads both roots, because an installed copy self-updates by
asset name and the dashboard's single-instance lock lives under those directories.
<!-- SECTION:FINAL_SUMMARY:END -->
