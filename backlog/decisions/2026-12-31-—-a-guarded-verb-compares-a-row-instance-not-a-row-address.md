---
id: decision-303
title: 2026-12-31 — a guarded verb compares a row instance, not a row address
date: '2027-01-02T10:59:54Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** an opaque `instance_id` on `ProjectEntry`, minted by the three writes that REGISTER a
row (ordinary create, fork, broker staging), carried unchanged by rename, restart and tier changes,
published on `SessionSummary`, captured when a confirmation or composer OPENS, and compared through
`--expect-instance` on `--remove` and `--message` before any kill, receipt, prune or keystroke.
Existing rows are stamped by `Registry::migrate_instance_ids`, which the dashboard runs on its own
registry before its first actionable frame.

**Evidence:** `docs/SPEC.md` ALREADY PROMISED this — "If a new session takes that id and folder
first, the removal MUST change nothing" — and the code did not keep it. `pmtui-codex` measured the
remote half on 2026-12-30 (with `alpha` recreated under a different root, `session --message`
reported `Changed` against the replacement, whose new pane was the only one live) and then the LOCAL
half at `814659a` with no ssh and no async dispatch at all: open the real delete confirmation, remove
and recreate at the same root and id, press `y`, and the replacement's driver recorded the
termination with its state directory gone. Production create, registry, state and remove code; only
tmux faked.

**Rejected: comparing the derivable fields,** which was my first plan and is not a matter of
thoroughness. `create(Standard) → remove → create(Standard)` in one folder yields two rows agreeing
on `(id, root, session, conversation_id)` EXACTLY: `tmux::session_name` is a pure function of
`(id, root)` (`src/tmux/session_names.rs`) and `create_core` sets `conversation_id: None`, so
refusing two `None`s would refuse every genuine fresh row. `--expect-root` was worth having for the
message case alone and is NOT an identity guarantee for a removal.

**Rejected: guarding only a DELEGATED verb.** I argued the window needed a far host and an ssh round
trip. The measurement above shows the window is `d` → `y` inside one process, so a local exemption
accepts a loss rather than describing its absence. This was the second time in one day I reasoned a
narrow scope was enough and was wrong; the general lesson is that arguing from where the asynchrony
is describes where one happened to look.

**Rejected: hiding the token in pmd-owned state.** It guards a STALE REQUEST, not a forger. Against
the same OS user nothing here resists anything, and moving it would make an ordinary Standard row
depend on an optional pmd. A human who deletes the field makes old confirmations fail CLOSED, which
is the safe direction. Specified by `pmtui-codex`, which corrected my classification.

**Consequence:** `Some` IS the request for the guard, so an unguarded CLI call keeps its old
behaviour, including falling through to reap the orphan pane of a row already gone. Nothing mints in
deserialize, in `--list`, or while evaluating the guard — a mint at guard time would hand the
confirmation the very token it is meant to compare against. The migration must be RERUNNABLE because
a writer that predates the field DROPS the field on save (measured by `pmtui-codex` against the
installed v0.5.0: `session --rename` exited 0 and dropped a seeded id), and a rerun mints a NEW token,
which correctly refuses a confirmation captured before it. `Refusal::Stale` exists as its own variant
for one reason: the `Err` arm cleared the human's message draft unconditionally, which is right for a
row that is genuinely gone and wrong for an identity refusal.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

