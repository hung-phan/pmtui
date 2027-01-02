---
id: decision-159
title: 2026-12-11 — the top bar's `Switch` label sheds before `n`'s
date: '2027-01-02T10:56:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — `top_controls` has three tiers: both labels, then `/` key-only with `n` still
  labelled, then both key-only. Each is tried from 72 columns, against what the lead leaves. It
  applies on both tabs: a review sweep of widths 72-140 found the middle tier at about 91-97 on the
  Sessions tab and 94-100 on the Tasks tab with a need-you chip, where both labels used to go.
- **Why** — found in the gallery at 100x28, the primary laptop size: on the Tasks tab the labelled
  controls needed 26 columns and had 25, so both labels went and the bar read `/  ·  n`. `/` opens
  the same switcher in every view, while `n` makes a session on one tab and a task on the other,
  so a bare `n` is the badge that says least. With the middle tier it reads `/  ·  n  + Task`.
- **Rejected** — a shorter `+ Task` label: `New` on the Tasks tab reads as a new session, which is
  the confusion the label exists to prevent.
- **Evidence** — `the_tasks_tab_keeps_the_label_on_n_when_switch_has_to_go` fails on a revert.
  `scripts/pmtui-dogfood.sh --sizes 80x24,100x28,120x32` keeps both labels at 80 and 120 on both
  tabs, and the middle tier at 100 on the Tasks tab only.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

