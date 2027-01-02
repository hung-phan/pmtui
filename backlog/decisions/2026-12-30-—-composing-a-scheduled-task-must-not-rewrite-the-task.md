---
id: decision-280
title: 2026-12-30 — composing a scheduled task must not rewrite the task
date: '2027-01-02T10:59:24Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** an editor save of the Task field runs `advise::flatten_to_one_line`, which joins lines
and swaps control bytes but leaves an ordinary run of spaces alone; a buffer that cleans to nothing
is an EMPTY SAVE that keeps the draft; and a task over `scheduler::MAX_TASK_BYTES` (4 KiB) is
refused by every writer — the form's Enter, the editor save, and `pmtui schedule --task`.

**Evidence:** `pmtui-codex` reviewed `6b19287` on the real dashboard and measured three save
defects, each on hardware rather than against a fixture.

1. A task reading `check "a  b"`, `VISUAL=/bin/true`, `^E` then Enter, came back as
   `check "a b"` — the editor changed not one byte. The handler ran
   `advise::sanitize_control_bytes`, whose `split_whitespace().join(" ")` is right for pane text
   and wrong for a buffer a human saved. A no-op must be a no-op.
2. 70,000 ASCII bytes saved happily. On an equivalent due entry real pmd SPENT the occurrence and
   the broker then answered `failed`/`invalid_request` with "the file is larger than 65536 bytes"
   (`src/spawn/files.rs`, `MAX_REQUEST_BYTES`). The day was gone and the refusal reached nobody
   who could fix it. The gate belongs at the save, where a human is reading.
3. A file holding only byte `0x05` reported "task updated" and emptied the draft; the next Enter
   refused with "describe the task". The disk entry survived, the typed text did not. The paste
   path at `keys.rs` had always ignored a cleaned-empty result; the editor path had not.

A fourth, found while fixing: with the form already closed the handler still said "task updated",
and a test at `tests/schedule.rs` had written that down as expected. Nothing took the text.

**Alternative rejected:** bounding the task only in `spawn`, where `MAX_REQUEST_BYTES` already
refuses. That is the gate that MEASURED wrong — it fires after pmd's latch, so the cost is a
skipped day rather than a message. 4 KiB matches `advise`'s `MAX_GOAL_BYTES`, because a task is the
same kind of prose: it becomes the job's prompt.

**Consequence:** `sanitize_control_bytes` and `flatten_to_one_line` sit next to each other in
`src/advise/pane_text.rs` so the difference stays visible; pane text keeps the collapsing one. A
new writer of `ScheduleEntry.task` must call `scheduler::task_refusal`.

**Also measured, and left alone.** `^X^E` works on real hardware. `keys.rs` tests
`contains(CONTROL)`, so Ctrl+Alt+E and Ctrl+Shift+E open the editor too, and `Alt+E` alone is
swallowed — harmless, and narrowing it would cost a modifier mask for no reported trouble. An
editor command WITH ARGUMENTS (`EDITOR="code --wait"`) is still unsupported in all five handoffs:
`Command::new(editor).arg(tmp)` passes the whole string as the program name. That is pre-existing
and wants a decision about shell splitting, so it is a backlog row and not part of this change. A
nonblank but unlaunchable `$VISUAL` deliberately does NOT fall back to `vi`: the refusal names what
the human chose.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

