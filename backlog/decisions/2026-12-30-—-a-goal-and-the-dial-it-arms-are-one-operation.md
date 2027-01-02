---
id: decision-299
title: 2026-12-30 — a goal and the dial it arms are one operation
date: '2027-01-02T10:59:49Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** `--goal` and the `--tier autopilot --start-pmd` it may arm run as TWO STAGES IN ONE
WORKER, under ONE session slot, through to the final answer. The destination — host, registry, id —
is captured once at dispatch, and the worker builds every argv from that. Shape specified by
`pmtui-codex` when I asked it for a view before writing.

**Alternative rejected:** two dispatches chained through the drain, which is what the converted
report-only verbs would suggest. The second write is allowed ONLY by the first's CONFIRMED success,
and two slots cannot express that: between them a poll can move the row, the per-session gate would
refuse the second as a duplicate of the first, and a chain dropped anywhere leaves AUTOPILOT ARMED
OVER AN UNWRITTEN GOAL — a far session nudging the old direction under a status that said otherwise,
which is the defect `--goal` was added to fix.

**An UNKNOWN goal does not arm the dial either.** ssh dying after dispatch leaves the goal possibly
written, and "possibly" is not confirmation. This needed saying twice because the two cases have
different wording and a mutation proved they need different TESTS: treating unknown as success
survived the refusal case alone.

**The goal's fate is reported even when the dial is not set.** The inline version had
`if tier == Sent { report }` with NO else, so a refused dial reported only its own refusal and the
human never learned the goal WAS written. Found by reading the code for this change, not by a test,
and fixed here rather than recorded — `tier_outcome` always names both halves.

**An empty goal writes nothing and is reported as KEPT, not saved.** `--goal` refuses empty text on
purpose, because over ssh an empty argument is far more likely a shell that expanded to nothing than a
human meaning "leave it alone". The old goal stands, so "saved" would be a small lie; the dial still
needs sending, which is the one case where stage two runs alone.

**A REFUSED DIAL IS NOT A DIAL THAT IS OFF.** The first wording said "autopilot is NOT on", which the
exit code cannot support: `session_ops` writes `config.json` BEFORE the resume that can fail, so a
contended lease answers exit 3 `changed:false` with the dial already on disk. `pmtui-codex` measured
it against a real scratch registry. Every refused or unknown dial now says "the autopilot change did
not complete … read the row", and the partial write itself is a row in `docs/review-backlog.md` —
reordering a file `Daemon` reads does not belong inside a dispatch change.

**AND A SUCCESSFUL DIAL CAN CARRY A WARNING.** `session_cli` appends "— but pmd could not be started
(…)" to the detail of a tier write that EXITED 0, so a receipt composed here that ignores the detail
drops the one fact that matters: the dial is set and nothing is driving the row. Also `pmtui-codex`,
by tracing the CLI.

**Consequence:** the `--start-pmd` compatibility retry is now ONE free function,
`run_verb_with_start_pmd_fallback`, shared by the inline path and this worker. It was about to be
copied, and a second copy of a compatibility rule is exactly how six wordings of "no document" came to
disagree — see "which failure it was has one definition, not six compromises" (2026-12-30). It fires
only on an affirmative `usage_error`, never on an unknown transport outcome, because a retry there
could repeat a verb that already applied.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

