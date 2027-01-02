---
id: decision-277
title: >-
  2026-12-30 — the scheduled task is composed in `$EDITOR`, by the create form's
  own key
date: '2027-01-02T10:59:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** the Scheduler form's TASK row takes `^E` to compose the task in `$VISUAL`/`$EDITOR`,
falling back to `vi`. `^X^E` works too, so the readline chord the owner asked for does what they
expect. Folder and Time have no editor.

**Evidence:** the owner asked for `^X^E`. The chord already existed in `composer.rs` for the `s`
composer and the goal field, but the Scheduler form wraps `CreateForm`, which has no chord handling,
so it never arrived.

`^X^E` is NOT a prefix state machine here, and the reason the composer has one does not apply. In a
`TextArea`, bare `^E` is readline's end-of-line, so the editor needed a prefix to reach it. A
one-line `Field` has no readline map, so bare `^E` is free — and `handle_create_key` has bound bare
`^E` on this same `CreateForm` since it shipped, so a prefix here would make one struct answer to two
chords. `^X` is already swallowed by the form's CONTROL guard, so `^X^E` arrives as `^E` and works;
verified under real tmux. **The risk, recorded rather than designed around: if anything ever binds
`^X` in this form, `^X^E` breaks.**

**Alternative rejected:** putting the chord in `CreateForm` itself, which is shared with the `n`
create flow and would have changed that surface too. Also rejected: a keybar chip, which
`Scope::ScheduleForm` would draw on every row including the two that have no editor. The per-field
hint names the key on the Task row only, because `^E` elsewhere can only do nothing.

**Consequence:** the form is NOT closed before the handoff, unlike `escalate_send`. That is what keeps
the attested `Owner` and a create's `--op-id` alive across the editor, so a far task still submits
with `--expect` and the same operation id. → "a scheduled task's host is its registry, not a field on
the task" (2026-12-29). A multi-line save is flattened through `advise::sanitize_control_bytes`, the
same cleaner a paste into this form already runs, because Task is one line in the list and one
`--task` word on the wire — and the status says when it joined, because silently eating a human's
paragraph breaks is how an editor handoff earns distrust. A non-zero exit or an empty save keeps what
was typed.

**AND IT FOUND A BUG IN EVERY OTHER HANDOFF.** `editor_command_from` was `visual.or(editor)`, so a
shell exporting `VISUAL=` handed it `Some("")`, which beat `$EDITOR` and beat the `vi` fallback.
Brief, goal, directive and send all died with `could not launch editor ""`. It was hit LIVE under
real tmux while adding the fifth handoff, and no test covered the empty case — the three that existed
covered both-set, editor-only and neither. An empty variable is not a choice of editor.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

