---
id: decision-17
title: >-
  The list is grouped by MACHINE, ordered by last active, and state is on the
  row
date: '2027-01-02T10:54:21Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — a section of the SESSIONS list is the machine a session lives on: this one first,
  then each host by name, derived from the rows present (`row_groups`). Inside a section the order
  is NEEDS-ATTENTION first, then most-recently-active, with a never-reported row last. The retired
  sections were urgency (`NeedsYou → Autopilot → Standard → Paused`); a session's state is now
  carried by its own state word and hue, plus a `· N need you` count on its machine's header. The
  host is named in three places — that header, the preview head of the selected row, and any
  overlay that acts on the session — never on the row.
- **Evidence** — the user asked for it after running a ten-session fleet on one devbox: the four
  urgency sections scattered one machine's sessions across all of them and answered "what is wrong"
  rather than "whose box is this". The host and activity keys fall out of the standard orderings,
  which is why they are spelled as they are: `Option<String>` puts `None` before `Some`, so local
  sorts above remote for free, and `Reverse(Option<Epoch>)` puts the largest timestamp first and
  `None` last. Rendering it against that fleet — not a test — caught the row's `@host` chip becoming
  27 columns of repetition on each of ten rows under a header that already said it, having evicted
  the engine and the cadence; dropping it brought both back (`needs you [A] · claude  2h`).
- **"AN ATTENTION ROW IS NEVER SCROLLED OUT OF SIGHT" WAS NEVER IMPLEMENTED** — and the first cut of
  this entry cited it as the reason a needy-first sort key was unnecessary, which was false twice
  over. `ls.select` is the list's only scroll control and ratatui scrolls to the SELECTION alone.
  The old urgency sections put a needy row at the top of the LIST, which is not the screen: with the
  selection below it, it scrolled away then too. Measured after review: eight sessions in the
  15-row stacked tier, selection on the last row — the needy row AND its section header are off the
  top, with needy-first sorting in place. A viewport shorter than the distance between two rows
  cannot hold both, so the claim is unachievable in general. `docs/SPEC.md` said MUST and now says
  what the code does; `AGENTS.md` carries the negative result so it is not re-added.
- **Rejected, and declined again later** — COLLAPSING THE PAUSED TIER to one line per machine
  ("9 paused, newest gpubox 1w", expandable). Offered after seeing a fleet that is nine paused
  rows out of ten, where about 27 of 30 lines are dormant; declined. Do not re-propose it as an
  idea - it has been looked at with the real fleet in view. Also moot: defaulting an unlabelled
  host's display name to the hostname's first component, since a LABEL is the intended mechanism
  and setting one gives `@devbox` immediately.
- **Rejected** — leaving the order purely by activity. The user asked for last-active, but a needy
  row with a stale `last_activity` sorted LAST in its section, which is the opposite of the
  product's one job; needy-first inside the machine is one `then_with` and costs nothing. Also
  rejected: an offset nudge to force a needy row on screen — a second scroll authority fighting
  `ls.select`, for a guarantee a short viewport cannot keep. And rejected: leaving the chip on the
  row for a section scrolled past its header — the preview head answers that for the row the human
  is on, at no cost in list columns.
- **Consequence** — the needy COUNT is the accounting that replaced the `NEEDS YOU` group, so
  `group_header` sizes its tail FIRST and the machine name is what shortens. BOTH ARMS must honour
  the budget: the first cut left `THIS MACHINE (n)` a fixed literal, so at `MIN_W` ratatui clipped
  the count off the one section every user has, and routed the host arm through `host_chip`, which
  returns EMPTY below its floor, so a narrow remote section read `" (3)"` and named no machine. The
  header now uses `truncate_left(host_name(..))`, which has no floor. Verified by render at 28, 34
  and 44 columns against a real host: the count survives all three; at 28 the name is down to `@…`,
  which still distinguishes a remote section from `THIS MACHINE`, and that is the floor accepted.
  Lineage also became unconditional in practice — a spawn happens on its parent's machine, so the
  two are never in different sections, and `row_depth`'s "ancestor outside the group" arm is now
  reachable only from registry data a spawn cannot produce. `RowGroup`, `ROW_GROUPS` and
  `Posture::sort_rank` are gone; `row_group` is `v.host.as_deref()`.
- **A NEW INSTABILITY, recorded not fixed** — `last_activity` moves a row to the top of its machine
  every time its agent writes state, which is every poll. The old posture key changed rarely. The
  `refresh` keep-the-selected-id guard protects the cursor, but `j` then `Enter` can still land on a
  row the eye did not pick. Needy-first blunts it for the rows that matter. If this bites, the fix
  is a sort epoch that only re-ranks on a cadence, not a change of key.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

