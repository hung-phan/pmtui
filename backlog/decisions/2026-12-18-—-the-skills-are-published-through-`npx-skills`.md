---
id: decision-192
title: 2026-12-18 — the skills are published through `npx skills`
date: '2027-01-02T10:57:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `skills/` is the published source, installed with
  `npx skills add hung-phan/pmtui -g -y -a claude-code -a codex --skill pmtui-worker pmtui-spawn
  pmtui-message pmtui-coordinator` (the vercel-labs `skills` CLI). The three `agent-manager-*`
  skills are renamed `pmtui-worker`, `pmtui-decider`, `pmtui-coordinator`. pmtui and pmd write no
  skill files: the launch-time `.agents/skills` copies, the `.claude/skills` symlinks and every
  freshness check are gone. `install.sh` runs the command after each install or update, pinned to
  the release it installed (`main` for a source build) as `owner/repo#<tag>`; without `npx`, or when it fails, it prints
  the command and the install still succeeds. pmd checks only whether the engine finds
  `pmtui-worker` (`<root>` then `$HOME`, `.claude/skills` for Claude, `.agents/skills` for Codex) to
  pick the nudge's lean form or its inline fallback; `pmd doctor` warns about each missing skill,
  with the command as the remediation. The decider and the repo's `pmtui-ui-testing` carry
  `metadata: internal: true`, so the CLI does not offer them. The spawn, message and coordinator
  skills now stop when `PMTUI_BIN` is not set, because a user-level install loads them in sessions
  pmtui did not start.
- **Why** — the human: creating `.agents` and `.claude` in every project "is not the long term
  solution"; expose the skills folder, rename to `pmtui-*`, have the installer run the install, and
  "retire all the logics that try to ensure the skill is up-to-date". Pinning to the release tag
  makes "update the binary" also "update the skills", so no freshness code is needed.
- **Evidence** — `npx skills add <this tree> --list` (CLI 1.11.0) lists exactly the four published
  skills once `internal: true` is set; before, it listed six. A global install into a scratch HOME
  with the command above exited 0 and wrote `~/.agents/skills/<name>/` plus a
  `~/.claude/skills/<name>` symlink to each. The pin is `owner/repo#<tag>`: the CLI's own source
  reads a `#` fragment as a git ref from 1.5.0, while `@<tag>` is a version pin only from 1.8.0 and
  a skill filter before it (read from the published 1.1.0-1.11.0 tarballs). `npx skills add
  'hung-phan/pmtui#v0.3.31' --list` listed that tag's skills; an unknown ref failed with "Remote
  branch ... not found".
- **Migration** — older releases left `.agents/skills/{agent-manager-worker,agent-manager-coordinator,
  pmtui-spawn,pmtui-message}` and their `.claude/skills` links in each project, and the engines still
  load them. pmtui does not delete them (files in the user's tree). `pmd doctor` reports each skill
  only as found or missing, and never compares a copy's text: a project-level `npx skills add` is a
  legitimate install, and its version is the user's choice. It warns separately about
  `agent-manager-*` folders, with a shell-quoted `rm -rf`, and names a folder only when it resolves
  inside the project and outside the user's own skill folders. Old `pmtui-spawn`/`pmtui-message`
  project copies are left to a README upgrade note: telling them from a project install by
  `skills-lock.json` was tried and rejected, because a review showed it misfires both ways — a
  project rooted at `$HOME` (or linking its skills folder there) would be told to `rm -rf` the
  user's global install, and `--no-lockfile` or `lockfile: false` installs write no lock. `.gitignore` keeps
  ignoring those folders, so a checkout an older pmd wrote into cannot commit them. A machine
  updating from an older release runs the OLD installer, which has no skill step; the next day's
  update, run by the new installer, installs them.
- **Install path** — `install.sh` runs the skill install on every install and every update,
  including an `--update` that finds the binaries current, and records nothing: `npx skills add` is
  idempotent, so an offline or failed install is retried by the next update. `npx` runs under
  a watchdog (`AGENT_MANAGER_SKILLS_TIMEOUT`, 120s), because the background update holds
  `update.lock` while it runs. `INSTALL_COMMAND`, which doctor prints, is pinned to the binary's
  own `v<version>`, as the installer is. A non-numeric or zero timeout falls back to 120s, because
  `sleep` of one returns at once and the watchdog would kill `npx`. `--uninstall` prints the
  `npx skills remove` command and leaves the skills. The check reads `$CLAUDE_CONFIG_DIR/skills`
  for Claude when it is set, as `npx skills` installs there; the caller resolves that folder once
  (`skills::UserSkillDirs`), so a test passes explicit folders and the variable cannot leak in. pmd re-checks `pmtui-worker` on every sweep, so a removal is seen.
- **Rejected** — keeping the launch install as a fallback: it is the per-project litter the human
  asked to remove, and a project copy outranks the user-level install. Comparing installed copies
  with the embedded text in doctor, or stamping the installed ref in `$STATE_DIR/skills`: both are
  freshness logic the human asked to retire. Auto-deleting copies
  older pmtui wrote into projects: they are files in the user's tree, so doctor names them for the
  human. Running `npx skills remove` from `--uninstall`: the skills may serve other installs; the
  command is printed instead. A runtime marker that makes `pmtui spawn` refuse inside a job: a job's
  argv already unsets `PMTUI_SESSION`, `PMTUI_STATE_DIR` and `PMTUI_BIN` (`build_job_command`), so
  the command exits 1 `not_in_a_session` there even when a user-level install shows the job the
  spawn skill; a second mechanism would guard the same door. Walking parent directories or reading `CODEX_HOME` in the check: a
  shortcut, noted at `skills::installed`.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

