---
id: decision-250
title: 2026-12-23 — a person may name the server a record never did
date: '2027-01-02T10:58:46Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`remove` refused a launched row whose records name no tmux server, and the harvest would not retire
it for the same reason, so such a row could be cleared by NO MEANS AT ALL
(`docs/review-backlog.md`, "a launched row nothing can place cannot be removed at all"). The
refusal itself is right and stays: the version that dropped the row anyway published `cancelled`
naming the REMOVING server, pruned a running child's clean worktree and purged its output, measured
by `pmtui-codex` over real tmux on 2026-12-21.

**Chosen: `pmtui session --remove --yes --launched-on <socket>`.** What is actually missing is one
fact — which server — and a person can read their own tmux servers while the product cannot guess.
So the flag supplies the endpoint the record lacks, and everything after it is the ORDINARY removal:
the mismatch check, `attest`, the kill, the prune, the purge and the receipt all run against the
named server. `reach_for_removal` substitutes it in ONE place and only for `Endpoint::Unknown` on a
launched row, so it can neither overrule a record nor become the asking process's own socket, which
`endpoint_of` forbids (→ "an endpoint nothing names is not an endpoint known to be empty"). The
refusal is now ANSWERABLE rather than terminal, and names the command.

This ANSWERS → "An unplaceable launched row is REFUSED, and that leaves a dead end on purpose"
(2026-12-21): the refusal stands, the dead end does not. Its sentence gains one trailing clause
naming the command, so the text quoted verbatim in → "a refusal names every loss it prevents, and
leads with the id" (2026-12-22) is now that sentence plus that clause; the three losses and the
id-first shape are unchanged, and that entry's test still pins them.

**What it does not promise.** It is NOT a forget. It kills and deletes what any removal does, and it
asserts nothing about whether the child is still running. The automatic harvest is unchanged and
still will not retire a row it cannot place — a machine naming a server is the mistake the refusal
exists for. `--forget` and the abandonment receipt state remain unbuilt.

**Alternatives rejected.**

- **Build `--forget`** (`docs/superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md`):
  NOT BUILDABLE AS WRITTEN — three revisions, three refuted central claims, five open gates — against
  an affected population that is currently ZERO rows. Disproportionate.
- **Drop the row while killing and deleting nothing.** It loses twice over: with no receipt the
  parent polls for ever, and `live_child_budget` counts row views, so releasing the seat gives a real
  concurrency of `MAX + N`. That spec's budget bullet is the full argument, and it is why the verb
  marks rather than deletes. Fixing either needs the gates above.
- **Reach `retire`.** It kills no terminal, but `drop_row` still prunes the worktree and purges the
  state of a child that may be RUNNING — the `#209` loss, and the thing `is_job_terminal: false`
  reintroduced in that spec's v1. → "retirement proves an exit, removal ends one".
- **Probe this server and adopt the socket when a pane of the row's name answers.** This is
  "repaired by adopting whoever now holds the socket … wearing a migration costume"
  (`LaunchRecord::server`), and it would also re-block the common case: an old row's terminal is
  usually long dead, so requiring presence refuses the row again.
- **Improve the message only.** The wording was already fixed on 2026-12-22 (→ "a refusal names
  every loss it prevents, and leads with the id") and the dead end survived it, which is what the
  row stayed open for.

**Consequence.** `session_ops::remove` takes `launched_on: Option<&str>` and every caller decides:
the CLI passes the flag, `App::remove_project` passes `None`, because a keypress is consent to lose
the row and not a claim about where the child is. A person who answers from the wrong dashboard is
refused by name rather than having the namesake on theirs killed.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

