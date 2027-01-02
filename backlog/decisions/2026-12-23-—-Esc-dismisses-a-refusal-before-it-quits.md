---
id: decision-235
title: 2026-12-23 — Esc dismisses a refusal before it quits
date: '2027-01-02T10:58:27Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A remote row refuses the writes that belong to its host (`e`, `w`), and the refusal is a STATUS
LINE: no overlay opens. `Esc` on the dashboard set `should_quit`, so the press right after a
refusal dropped the reader out of the TUI.

**Evidence.** Measured twice on the real fleet, from the laptop's dashboard against this devbox.
With the selection on a remote row, `e` gives "the decider engine + model belongs to devbox — press
Enter to open pmtui-claude there…", 0 overlays open, and ONE `Esc` exits pmtui at once. The laptop
reported reading the line as a question and answering "no" with `Esc`. It lost its own dashboard
the first time.

**Chosen.** In `Normal` mode `Esc` clears a non-empty `App::status` and quits only when there is
nothing to dismiss. The rule is on the STATUS, not on `e` and `w`: every "belongs to `<host>`" line
has this shape, and so does every other refusal. `q` is untouched and still exits in one press, so
no one loses a fast quit. This is the same shape as `q` closing the help overlay — one reflex press
must not drop you out, a second one still does.

**Rejected.** A dismissable overlay for the refusal: heavier, and it would capture `Enter`, which on
a remote row already means attach — the very action the refusal points at. Special-casing `Esc`
after `e` and `w` alone: it leaves the same trap on every other status line.

**Known limit, REPRODUCED in real tmux by `pmtui-codex`.** A status the pane never draws leaves the
first `Esc` doing nothing visible. At 80x24 a scratch settings-parse status was on screen; at 80x7
the only text was "Terminal too small (80x7) * min 24x8", the first `Esc` left the pane
byte-identical, and the second exited. The keybar's own drop (`keybar.rs:477`, a status with too few
columns to read) is a second route to the same place. STALENESS IS NOT THE MECHANISM for either:
`status_is_stale` is consulted only in `keybar_layout`'s non-`Normal` arm. Severity is low and `q`
works, so no overlay was added. Lifting it means scoping the dismissal to the status the last frame
actually DISPLAYED — the width alone does not answer that, because the drop depends on what the
chips took.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

