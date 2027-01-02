---
id: decision-352
title: the word follows the pane the glyph follows
date: '2027-01-02T11:01:00Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-02. Two reports from the human on v0.5.11: *"i have session on pmtui-claude, that is not in
autopilot any more but the state still do monitoring"*, and *"agent-state-tracker-claude is working
and the glyph display correctly, but the state still show idle"*.

ONE CAUSE, TWO HALVES. `display::status_category` has long bucketed an UNDRIVEN row on the pane — its
own comment says `v.posture` is *"a FROZEN snapshot — stale in BOTH directions"*. The state WORD read
the ledger instead.

**The working half.** `refresh`'s override demanded `agent_working == Some(true)`, while the glyph
counts a live pane that is not CONFIRMED idle as running. The dashboard's gate needs several
byte-stable frames, so `None` there means "live, not yet confirmed idle". That gap IS the second
report: a correct filled glyph beside the word `idle`. The override now uses the same reading.

**The frozen half.** Nothing demoted a ledger `Monitoring` once the tier left Autopilot, so the word
sat there for the life of the session. `view::agent_loop` now reconciles the ledger against the
agent's MARKER, which is the file that tells a live self-report from a stale park.

**A FIRST ATTEMPT WAS WRONG IN THREE WAYS, and `pmtui-codex` measured every one of them against
private-tmux probes on both revisions. It was reverted rather than patched.**

1. IT SHARED ONE PANE PREDICATE WITH THE SESSION LISTING. `agent_working == None` means the OPPOSITE
   there: the listing re-reads a pane once and leaves `None` when it did NOT move. So a quiet
   Standard pane with an open Publish stop crossed as `state=working, needs_you=false`, and the far
   board moved it from NeedsYou to Pending — a decision hidden on another machine. The predicate is
   now `refresh`'s alone and says so in its own doc.
2. IT TREATED `!session_live` AS DEATH. `render::terminal_known_gone` is literally `!v.session_live`,
   and in the listing that flag comes from a probe whose failure is indistinguishable from an
   absence: `is_alive(..).unwrap_or(false)`. A valid `Monitoring` marker with a LIVE pane read
   `fresh` when the probe answered from an empty socket or errored. That is `AGENTS.md`'s own
   invariant — *"Silence is not death"* — and the demotion is gone.
3. IT DEMOTED ON ANY `parse_report` ERROR. `Err` covers malformed, oversized and unreadable, not
   only missing. Malformed JSON over a `Monitoring` ledger read `fresh`. It now asks the filesystem
   whether a marker EXISTS and keeps the posture whenever there is one it could not read.

The third of these was my own listed question to the reviewer and the first two were not; the shared
predicate in particular looked like the whole insight. THREE COPIES OF A RULE ARE NOT ALWAYS ONE RULE
— `refresh`, `message_cli` and `status_category` read the same field with three different
confidences, and unifying them was the defect rather than the fix.

THE AGENT'S OWN `monitoring` SURVIVES A QUIET PANE, which
`the_preview_hides_the_schedule_when_nothing_drives_the_row` has pinned since the Standard-row
countdown was removed: the worker wrote it and the worker still runs. That test is UNCHANGED here,
and the first attempt's failing it was the test doing its job.

**What this does NOT fix, and why.** A row whose marker says `monitoring` and whose pane is gone
still lists as `monitoring, no agent running` — seen on the human's own fleet. The distinction is
sound and the evidence is not: nothing in the listing can tell a refused probe from a real absence.
Fixing it needs a positive death signal of the kind `AGENTS.md` already demands for a destructive
step, not a falsy liveness flag.

AND A FOURTH ERROR CAME BACK IN THE FIX FOR THE THIRD. `Path::exists()` answers `false` for ANY
metadata error, not only absence, so a marker that is genuinely there read as gone whenever `stat`
failed. `pmtui-codex` exercised a self-referential `needs-you.json`, where `stat` returns `ELOOP`.
Absence is now established with `symlink_metadata` — which does not follow the link, so the entry
answers `Ok` — and only `NotFound` demotes. The same mistake twice in one change, once for a read
and once for a stat: A FAILED QUESTION IS NOT A NEGATIVE ANSWER.

Measured on the human's real fleet with the fixed binary: `blackbolt` and `start-up`, which have no
marker, moved from `monitoring` to `idle`. `SoundTroopers` and `prototypes`, whose markers say
monitoring, kept it.
→ "a frozen Fresh is as stale as a frozen needs you" (2027-01-02), the narrower fix this widens, and
"fresh draws as idle, and travels as fresh" (2027-01-02) for the word itself.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

