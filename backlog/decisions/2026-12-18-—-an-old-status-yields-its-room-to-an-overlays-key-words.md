---
id: decision-178
title: 2026-12-18 — an old status yields its room to an overlay's key words
date: '2027-01-02T10:57:18Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the keybar remembers the status text it last drew and when it first drew it
  (`App::status_seen`, `status_is_stale`). In a non-Normal scope, once that status has stood for
  `STATUS_FRESH` (15s) and `status_is_failure` does not match it, the chips keep their words when
  they fit with `KEYBAR_STATUS_FLOOR` columns left, and the status is truncated into the rest. A
  status younger than that keeps its whole reservation, exactly as before. The Confirm overlay's
  "any other key cancels" note keeps its room on that path.
- **Why** — answers "an overlay's key labels do NOT outrank its status (tried, reverted)", earlier,
  which named what a real fix needs: telling a status raised in the overlay from one left over. AGE
  tells them apart without stamping the ~50 sites that assign `status`: a refusal of what was just
  tried is fresh, and a 15-second-old "selected hands-on" or "restart cancelled" is not. Measured
  live at 80x24: the composer read `Enter · ^X^E · ^X^D · Esc` for as long as an idle status stood,
  and now regains `Send · Editor · Clear · Keep draft` 15s after it, with no keypress.
- **Rejected** — expiring the status (`docs/SPEC.md` shows the newest status line; here it is only
  truncated); applying it to Normal mode (its width tiers decide labels there, by design).
- **The clock restarts on every key but plain typing** — the review: keyed on the TEXT alone, a
  refusal repeated word for word (Enter into an attached pane twice, 15s apart) inherited the old
  stamp and was cut on the keypress that raised it. `handle_key`, which clicks reach too, now clears
  the stamp for any key that is not a plain character or Backspace; typing does not, or an old status
  would never yield while a human types.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

