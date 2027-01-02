---
id: decision-21
title: The restart confirmation says what will happen to THIS row
date: '2027-01-02T10:54:25Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — the confirm overlay's restart line is chosen by whether pmd drives the selected
  row: "Stops pmd, ends the agent + chat panes, restarts pmd." for a driven one, "Ends the agent +
  chat panes and starts the agent again." for any other. `render_confirm` takes a `driven` flag,
  read from the LISTING (`confirm_row_is_driven`), so a remote row answers for its own machine.
- **Evidence** — found by pressing `r` on a Standard row in a real dashboard, which is the only
  place that line is ever read: it promised a pmd cycle over an action that never touches pmd —
  `pmd_drives_row` is false for a Standard row by design, and `restarting_a_standard_row_leaves_
  the_shared_daemon_alone` exists to keep it that way. The existing overlay test asserted
  "Stops pmd" against its own STANDARD fixture, so the lie was pinned by a passing test.
- **Rejected** — dropping the pmd sentence entirely. It is the part a human most needs on an
  Autopilot row: `r` there stops the daemon that drives every other Autopilot session, and the
  dialog is where that is disclosed.
- **Consequence** — a test holds both wordings against both tiers. The one-line rule for this
  overlay stands: its prose is measured against the 60 columns the frame gives the body (58 and
  55 here), because a wrap mid-phrase has shipped before.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

