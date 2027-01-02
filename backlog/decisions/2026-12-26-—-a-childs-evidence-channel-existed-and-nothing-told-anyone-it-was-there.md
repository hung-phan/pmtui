---
id: decision-267
title: >-
  2026-12-26 — a child's evidence channel existed, and nothing told anyone it
  was there
date: '2027-01-02T10:59:07Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A receipt's `result.detail` holds up to `DETAIL_MAX`, 16 KiB. `pmtui-spawn/SKILL.md` mentioned it
ZERO times and `pmtui-coordinator/SKILL.md` mentioned it ZERO times. So a coordinator had a
two-level read of its children, breadth then depth, and no instruction anywhere said so. The owner
asked for "a coordinator that knows how to gather and get infos from its childrens"; the gathering
was already built.

**THE CHILD NEVER READS THE PARENT'S SKILL.** The lever is `src/spawn/prompt.rs`, the preamble every
job runs, which said `detail` was "what a person should read afterwards". Editing the parent's skill
to change what children write would have been INERT. This is the correction that mattered, and
`pmtui-codex` supplied it.

**There is no id-only read.** `spawn --request-id <id> --json` answers `--message is required`
(`spawn_cli.rs:351`). A later read REPEATS the dispatch with byte-identical arguments. That is a
dispatch verb: changed arguments conflict, and a terminal receipt whose request file is gone falls
through to `publish_request` and MAKES A SECOND CHILD (`spawn_cli.rs:485-507`, whose own comment
records that conflating the two questions "re-dispatched a task"). A skill that said "read the
receipt" without that would have duplicated children.

**Asserted is not observed.** `work.commit` is the dashboard's git observation; `detail` is the
child's own account. A reader checks a consequential claim against the artifact the child names.
Absent `detail` is ordinary rather than suspicious: a failed codex run and a fallback report both
produce none (`result.rs:193-209`), and it never implies success or earns a redispatch.

**The report step had the wrong priority, and we shipped it.** `pmtui-coordinator` step 5 said
"Write a fresh `status` that names each child's state and every blocker" — a roll call in a
one-line field. One line instead says which blocker holds the goal: "Release waits on the signing
decision; docs can proceed". States belong in the checkpoint, the next action in `next_step`, and
each human decision in its own stop. A coordinator must NOT invent a dependency to rank blockers.

**Rejected — a new `/pmtui-brief` skill.** It would read the same children through the same commands
the coordinator already runs. Two skills owning one read is how one of them goes stale. The owner's
question, "so, we are going to improve `/pmtui-coordinator` right?", is what killed it.

**Rejected — `/pmtui-triage`.** Proposed to separate a human-owned stop, an attached pane and a
latched decider, which look identical to an operator. The owner reports no such problem: "Normally
when my goal is good enough, the decider already does that." The symptom was inferred from one
question they asked weeks earlier, and they are the authority on whether it exists.

**Two guards in our own suite caught the first draft.** `src/skills/tests/coordinator.rs:67` refuses
`--wait` in the coordinator, because "two copies will drift", so the command stayed in the dispatch
skill. `src/skills/tests/spawn.rs:163` finds an error rule by the code it names, and a new paragraph
mentioning `request_conflict` hijacked that search, so the prose names the conflict without the code.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

