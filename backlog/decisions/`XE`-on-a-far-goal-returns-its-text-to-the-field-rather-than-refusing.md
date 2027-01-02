---
id: decision-4
title: '`^X^E` on a far goal returns its text to the field, rather than refusing'
date: '2027-01-02T10:54:08Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `^X^E` in the goal composer of a row on another machine opens `$EDITOR` on the
  buffer, and the drain (`BriefEditTarget::RemoteSession`) puts the result back INTO the goal
  field and runs `submit_goal_edit` — the same submit `Enter` runs, so it delegates `--goal`, and
  after `m` the dial, in that order. An empty or all-comment save sends nothing and, from `m`,
  arms nothing. The `Applies::LocalOverlay` chip gate and the key line's far-row variant are gone.
- **Evidence** — a human steering a devbox session hit "$EDITOR cannot reach devbox" and asked
  for the chord. The refusal's reason was that the editor path ended in a write to THIS machine's
  `brief.md`; returning the text to the field removes that write instead of the chord. It is the
  pattern `s` already used (`finish_pending_send` puts the text into the field and submits).
- **Rejected** — fetching the far `brief.md` to seed the editor: no verb reads it, and the
  composer already opens empty and says so. A separate delegating write in the drain: a second
  route to `--goal` would have to repeat the empty-save, goal-before-dial and failed-goal-no-dial
  rules the field's submit owns.
- **Consequence** — the remote goal composer and its editor cannot disagree on what is sent,
  because there is one submit. `docs/SPEC.md` also stopped listing the goal among the controls
  that refuse; that line was stale since `g` was delegated on 2026-12-08.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

