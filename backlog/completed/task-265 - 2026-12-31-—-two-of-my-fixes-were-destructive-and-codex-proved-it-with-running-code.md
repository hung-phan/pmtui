---
id: TASK-265
title: >-
  2026-12-31 — two of my fixes were destructive, and codex proved it with
  running code
status: Done
assignee: []
created_date: '2027-01-02T11:05:25Z'
labels:
  - journal
dependencies: []
ordinal: 265000
workflow_history:
  - at: '2027-01-02T11:05:26Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
I shipped five fixes for a row a user could not remove. Two were wrong in the dangerous direction,
and `pmtui-codex` broke both against real tmux rather than arguing about them.

- A MOVED SOCKET answers "no server" while the child is untouched. codex ran a real scheduled job in
  a clean worktree, renamed its private socket, and removed the row: exit 0, rows 0, checkout gone,
  receipt `Cancelled` — with server pid 1091105 and pane pid 1091360 alive and `pane_dead=0` through
  the moved path. I had ASKED whether that hazard was acceptable because the human types
  `--remove --yes`, and talked myself into yes. It is not: the confirmation authorises ending the
  job, and the receipt then claims that happened while the pane still ran.
- `/proc` ANSWERED WRONGLY across a pid namespace — a live server read as gone — and the pid string
  was never canonicalised: for live pid 322, `322` answered false and `0322` answered true, because
  the lookup used the raw text. I reproduced that second half here in a minute.

Per the standing rule, I REVERTED the commit to its parent rather than patching on top, then
re-applied only what was not destructive: `{error:#}` at the three read-failure sites, the
broker-lease ask with exit 3, and the stale-binary hint. `ServerAnswer::NoServer`,
`Attested::NoServerThere` and `recorded_server_pid_is_gone` are gone entirely.

Codex's fourth finding also landed: the yield request was age-only for 60s, so an ABANDONED marker
moved unrelated later brokers — two fresh drains both printed `broker stopped: HandedOver` with the
receipt still `Ready`. It now requires the requester to still exist, which is a hint and never
evidence. Two tests used `std::process::id() + 1` as "somebody else", a coin toss once liveness is
read; they now use pid 1 and a pid above any `pid_max`.

The user's original problem is therefore still open in the product, though their row is gone: a row
whose server is genuinely dead needs a person taking responsibility, or a `forget` that drops the
row without claiming the child is dead. That is a new capability, not a relaxed guard.

→ `docs/decisions.md`, "an address proves nothing about a server, and /proc proves nothing about
another namespace".
<!-- SECTION:FINAL_SUMMARY:END -->
