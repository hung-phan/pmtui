---
id: TASK-155
title: >-
  2026-12-20 — the UI-testing skill told contributors an autopilot row launches
  nothing
status: Done
assignee: []
created_date: '2027-01-02T11:03:34Z'
labels:
  - journal
dependencies: []
ordinal: 155000
workflow_history:
  - at: '2027-01-02T11:03:35Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `.agents/skills/pmtui-ui-testing/SKILL.md`. Its safety list said "a seeded idle
row launches nothing" and framed a leaked REPL as a consequence of pressing `n` or `enter`. It now
names the autopilot exception, warns inside step 6's own autopilot recipe, and kills the daemon by
pid in step 7 before either tmux server.

**Why** — I found it by leaking one. After driving a scratch dashboard I checked for stray processes
and found THREE `pmd` daemons and a live `claude --permission-mode auto` REPL still running against
`/tmp` with every dashboard gone. No key I pressed started them: `main.rs:844` calls
`ensure_daemon_for_enabled_autopilot` BEFORE the dashboard opens, because autopilot has to mean "it
runs", and step 6 of that same skill tells you to seed the autopilot tier to render a driven row. So
the skill's most useful recipe is also the one that silently starts an agent, and its cleanup block
killed the two tmux servers while the daemon and its REPL kept going — they outlive both by design,
since stopping pmd never kills a project terminal.

**Evidence** — `pgrep -af 'target/debug/pmd'` listed three scratch daemons, and the REPL's own argv
carried `--permission-mode auto --resume <cid> --add-dir /tmp/pm-race2/bot`. I confirmed the
mechanism in `src/bin/pmtui/main.rs:844` and `app/pmd.rs:69` rather than inferring it from the
status line. All of them are stopped, by pid, and the four real sessions on the default socket were
left alone. The rewritten text passes the ASD-STE100 linter at 0 violations.

**Follow-ups** — the product behaviour is correct and unchanged. This is a documentation fix only.
<!-- SECTION:FINAL_SUMMARY:END -->
