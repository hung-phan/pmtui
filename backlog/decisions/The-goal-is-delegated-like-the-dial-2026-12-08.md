---
id: decision-68
title: The goal is delegated like the dial (2026-12-08)
date: '2027-01-02T10:55:14Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `pmtui session --goal <text>` writes `brief.md` on the owning host
  (`session_ops::set_goal`, through `edit::apply_goal_edit`, the ONE write path). On a remote row
  `g` opens the ordinary composer and delegates the save, and `m` INTO autopilot opens the SAME
  composer and delegates the goal and then the dial from one prompt. `UiMode::EditingGoal` carries
  `host`, like every other prompt.
- **Why** — reported by a human: *"when i try to turn on automode for remote devbox, it only turns
  on the mode but doesn't allow me to enter and set the goal"*. Two halves, each defensible alone
  and wrong together. `cycle_tier` delegated `--tier autopilot` and RETURNED, skipping the goal
  prompt the local path runs first; and `g` refused, because `selected_brief` resolves `brief.md`
  out of THIS machine's registry and on an id collision would have written the local namesake's
  file. So a far session could be armed with autopilot and never given a direction from the
  dashboard — the directionless nudge the local path refuses outright, reached by the one route
  that had no gate.
- **THE PROMPT IS LOCAL, THE WRITE IS DELEGATED**, which is the rule four earlier bugs of this
  shape established. The openers must therefore NOT go through `selected_brief`; they build their
  state from the view alone.
- **THE FAR GOAL IS NOT READ**, and that is the one honest limitation. `brief.md` is on the other
  machine and the listing does not carry it, so the composer opens EMPTY and the band says
  "its current goal is not shown here". An empty save still KEEPS what is there, so the hazard is
  replacing a goal you cannot see, not blanking one.
- **An EMPTY `--goal` is a usage error**, unlike the dashboard's empty save. There, empty means
  "leave it alone" because a human can see the field they cleared; over ssh an empty argument is
  far more likely a shell that expanded to nothing, and reporting success for a write that did not
  happen leaves a far session on a stale mandate. On the autopilot path an empty save sends the
  dial alone — which is only safe because of the next bullet.
- **AND `--tier autopilot` REFUSES WITH NO GOAL ON DISK**, checked on the OWNING host, because that
  is the only machine that can read `brief.md`. The first cut of this change did not have it and
  was therefore only HALF a fix: `set_tier`'s doc says the goal check belongs to its callers, and
  this caller had none, so `m` on a remote row with an empty composer still armed autopilot with no
  direction. That is the ORDINARY case, not an edge one — a Standard session's intent goes into its
  launch Message, so its `brief.md` is normally empty, the delegating composer cannot show the far
  goal, and an empty save deliberately sends no `--goal`. The dashboard's local `m` has always
  refused that flip; the CLI now does too, which also closes scripted
  `pmtui session --tier autopilot`. TERMINAL (exit 1), because retrying changes nothing until a
  goal exists. Found by review AFTER this entry's first version claimed the hole was closed.
- **A FAILED GOAL MUST NOT FLIP THE DIAL**, the same rule as the local path: `Delegation::Sent`
  requires exit 0, so a contended far lease (exit 3) is not a write and the dial is not sent.
- **`^X^E` REFUSES on a remote goal.** The editor path ends in a local `brief.md` write, which for
  a far row names nothing here; making it work would need the far file fetched first.
- **Still refusing, and why** — `i` (`directive.md`), `e` and `w` (`config.json`) have no delegated
  verb, and `v` reads a ledger the wire does not carry. `v` is the next one a human will ask for:
  the audit view needs `decider_runs`, `autopilot_events` and `advice_queue`, which `remote_view`
  leaves EMPTY because `ProjectView` is never serialized — so it needs a new published projection,
  not a gate change.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

