---
id: TASK-140
title: >-
  2026-12-18 — the skills install through `npx skills`, and pmtui stops writing
  them
status: Done
assignee: []
created_date: '2027-01-02T11:03:18Z'
labels:
  - journal
dependencies: []
ordinal: 140000
workflow_history:
  - at: '2027-01-02T11:03:19Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `skills/agent-manager-{worker,decider,coordinator}` became `skills/pmtui-*`,
with every reference in code, nudge text, tests and docs. `src/skills.rs` keeps only the embedded
text, the names, `INSTALL_COMMAND` and `installed()`; the install, symlink and freshness code, its
`ProjectPaths` helpers, the launch-site callers in pmtui and pmd, and their tests are deleted.
pmd checks `installed()` for `pmtui-worker` on every sweep where it used to write it. `pmd doctor`
reports each of the four skills as installed or missing (`DoctorOptions::user_skills`, a
`skills::UserSkillDirs` the caller resolves once, `$CLAUDE_CONFIG_DIR` included), never comparing
a copy's text, and warns about `agent-manager-*` folders an older pmtui wrote (`project.N.legacy_skills`), only
where they resolve inside the project and outside the user's skill folders; the `rm -rf` hint
shell-quotes each path. A lock-file rule for old `pmtui-spawn`/`pmtui-message` copies was reviewed
and dropped (it could name the user's global install); README carries an upgrade note instead. `install.sh` gained `install_skills`, run after every install under a
120s watchdog (a non-numeric or zero `AGENT_MANAGER_SKILLS_TIMEOUT` falls back to 120), and on every update, including one that finds the binaries current (no record is
kept); `--uninstall` prints
the `npx skills remove` command. `INSTALL_COMMAND` and the installer pin `hung-phan/pmtui#v<version>`,
the ref syntax every skills CLI since 1.5.0 reads (`@` was a skill filter before 1.8.0).
`docs/GUIDE.md` now says pmd sets `PMTUI_BIN` only when a `pmtui` sits beside it; the
"a job cannot spawn by construction" comments and DESIGN/SPEC lines now name the real guard, the
job argv's `env -u` of the managed variables.
`metadata: internal: true` hides `pmtui-decider` and `pmtui-ui-testing` from the CLI. The spawn,
message and coordinator skills stop without `PMTUI_BIN`. `.gitignore` keeps ignoring the copies
older releases wrote into a checkout.

**Why** — the human asked to stop creating `.agents` and `.claude` in projects and to publish the
skills folder instead (decisions.md, "the skills are published through `npx skills`").

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`, `bash tests/install_sh_test.sh` (new
cases drive a fake `npx` on `PATH`), `bash tests/repo_contract_test.sh`. `npx skills add <tree>
--list` listed the four published skills; a scratch-HOME global install exited 0. A project
install wrote `skills-lock.json`; `--list` of `hung-phan/pmtui#v0.3.31` resolved the tag. `cargo
test` passes with `CLAUDE_CONFIG_DIR` pointing at a folder holding `skills/pmtui-worker/SKILL.md`. NOT run: the
coverage gate, `cargo audit`, the ignored tmux integration suite and the nudge judge.

**Follow-ups** — run the ignored integration suite and the nudge judge.
<!-- SECTION:FINAL_SUMMARY:END -->
