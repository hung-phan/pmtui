---
id: decision-324
title: proc is a hint about this process, never evidence about another
date: '2027-01-02T11:00:22Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2026-12-31, as the bound on what survived the reversal above.

`/proc` answers reliably about THIS process and unreliably about any other: `pmtui-codex` measured a
genuinely live tmux server reading as absent from a remover in a different pid namespace
(`pid:[4026532870]` against `pid:[4026531836]`), and a pid string that was never canonicalised
answered differently for `322` and `0322`.

So `/proc` may be read ONLY where a wrong answer costs nothing:

- `selfexec::running_a_replaced_binary` — about this process, and only ever adds a sentence.
- ~~the broker yield request's requester liveness~~ — WITHDRAWN the same day. I claimed a wrong
  answer there was free because the asker would retry, and `pmtui-codex` measured that the asker had
  already exited, so the handover simply stopped happening — and stopped existing at all on a host
  with no `/proc`. → "the asker waits, rather than the holder guessing who asked".

So the honest list is ONE entry long, and even the surviving one needed correcting for a different
reason → "a check whose true arm no test can reach is a check nobody has run".

Nothing that deletes, kills, prunes or publishes an outcome may read it. A pid is not an identity,
and an unseen pid is not a dead one. And "a wrong answer here is harmless" is a claim about the
whole SYSTEM, not about the read — twice today I made it about the read and was wrong both times.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

