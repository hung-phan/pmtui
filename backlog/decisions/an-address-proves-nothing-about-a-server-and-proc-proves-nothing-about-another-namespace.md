---
id: decision-325
title: >-
  an address proves nothing about a server, and /proc proves nothing about
  another namespace
date: '2027-01-02T11:00:23Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31. Two claims of mine, made earlier the same day, were wrong and destructive.
`pmtui-codex` broke them with running code rather than argument, and the commit carrying them was
REVERTED before it reached `main` — so the entries that argued for them are not above this one, and
this is the only record of them. They were titled "a dead server is an answer, not a silence" and
"a dead pid is evidence a socket cannot give".

**What they claimed.** That no server at a socket proves the launch's terminal ended, and that a
recorded `<pid>` with no `/proc` entry proves its server died. Each let `remove` reach
`Reach::AlreadyEnded`, which drops the row, purges the state, prunes the worktree and publishes
`cancelled` to the parent.

**How they fail, both measured on real tmux.**

- MOVE THE SOCKET and the child is untouched while its old address answers "no server". codex ran a
  real scheduled job in a clean worktree, renamed its private socket, and removed the row: exit 0,
  rows 0, checkout gone, receipt `Cancelled` — with server pid 1091105 and pane pid 1091360 alive and
  `pane_dead=0` through the moved path. A second run with a closed listener at the old path gave
  tmux's other wording and the same destruction. I had ASKED whether this hazard was acceptable
  because the human typed `--remove --yes`, and reasoned that it was. It is not: the human's
  confirmation authorises ending the job, and the receipt then says that happened while the pane
  still ran.
- `/proc` IS NOT A FACT ABOUT ANOTHER NAMESPACE. codex's remover sat in `pid:[4026532870]` and the
  live server in `pid:[4026531836]`; the helper returned `gone=true` against a genuine identity. And
  the string was never canonicalised: for live pid `322`, `"322:..."` answered false while
  `"0322:..."` answered true, because the path lookup used the raw text. Reproduced here
  independently — `01110714` reads as gone while that pid is alive.

**Chosen: both arms are gone**, and with them `ServerAnswer::NoServer`,
`Attested::NoServerThere` and `recorded_server_pid_is_gone`. The commit was REVERTED to its parent
and only the non-destructive fixes re-applied, rather than patched on top.

**The rule this restores**, which is older and was right: → "a socket path is an address, not a
server process". An address can be vacated, reassigned or renamed, and none of those is a statement
about the process that served it. Neither tmux diagnostic identifies the fate of the launch server;
substring matching also inspects a pathname the caller controls.

**What `/proc` may still be used for.** Nothing destructive. It survives in exactly two places, both
hints that decide no cleanup: `selfexec::running_a_replaced_binary` (a diagnostic sentence) and the
yield request's requester liveness (a wrong answer only makes an asker retry).
→ "proc is a hint about this process, never evidence about another".

**So the original problem is still open.** A row whose server is genuinely gone remains hard to
clear, and the honest route is a person taking responsibility — the `--launched-on` shape — or a
`forget` that drops the row WITHOUT claiming the child is dead: no cancel, no prune, no purge. Both
are a new capability, not a relaxed guard. `docs/review-backlog.md` carries it.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

