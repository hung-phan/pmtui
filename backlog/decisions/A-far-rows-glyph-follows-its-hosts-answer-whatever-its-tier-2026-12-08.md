---
id: decision-67
title: A far row's glyph follows its host's answer, whatever its tier (2026-12-08)
date: '2027-01-02T10:55:13Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Dashboard rendering" group in `docs/decisions.md`.

- **Decision** — `status_category` has a `v.host.is_some()` arm of its own, ABOVE the
  `tier == Some(Standard)` arm: a remote row is running when `agent_working == Some(true)` and idle
  otherwise. The `Standard` arm's `match v.host` is gone, and that arm is now the LOCAL rule only.
- **Why** — the rule "a remote row is running only if its host says so" was real, and lived inside
  the `Standard` arm, so it was reached only for a row whose listing carried `tier: "standard"`.
  `SessionSummary::tier` is an `Option` the far side OMITS when it cannot read a dial, which is
  every session with no `config.json`. Such a row matched NO arm that reads the pane and fell to the
  final `else` — idle for ever, however hard it was working.
- **Evidence** — reported by the human a second time, after v0.3.8 fixed the far side: "the glyphs
  of the remote session on the row doesn't display green when i interact with the session". Measured
  on their own fleet: the far listing was CORRECT (`live: true`, and `working: true` whenever the
  pane showed a banner), and their row carried `tier` absent with `state: "fresh"` — its far state
  directory holds only `outbox`, no `config.json` and no ledger. So the defect was on the NEAR side
  all along, in the dashboard, not in the listing v0.3.8 had just fixed.
- **Proved end to end, A/B, in a real dashboard.** `RemoteHost.ssh_bin` is configurable, so an ssh
  stand-in ran the far command locally against a scratch registry and a scratch tmux socket, with a
  pane showing claude's `esc to interrupt` banner — a far row of exactly the reported shape
  (`tier` absent, `fresh`, live) but `working: true`. Released v0.3.8 drew `○ busybot` under
  `○ 1 idle`; the fixed build drew `● busybot` under `● 1 running`. Same far side, same row, only
  the dashboard binary different.
- **A DRIVEN ROW IS EXCLUDED** (`&& !pmd_drives_row(v.mode, v.tier)`), and that conjunct was MISSING
  from the first cut. Without it a far AUTOPILOT row on a `Monitoring` posture went idle whenever
  its host answered `working: null` — which is not exotic: the engine hook appends on turn
  COMPLETION, so the signal file does not exist for the whole FIRST NUDGED TURN of every session,
  and never exists with the hook off. `tests/chrome.rs` pins the LOCAL answer for exactly that state
  as running ("no turn-end hook ⇒ keep the running default"), so one session would have read `●` on
  its own machine and `○` on the fleet dashboard, beside a state line still counting down to its
  next check-in. Caught by review; I had recorded it as a deliberate improvement, which it was not.
  A driven row keeps the posture arms, so both machines answer alike.
- **NOT KNOWN IS NOT GREEN.** `refresh` blanks a stale host's rows to `None` precisely so an outage
  cannot keep a loud glyph on a row nobody can see, and this arm spends that third state on idle.
- **Rejected** — defaulting an absent tier to `Standard` so the old arm would catch it. The `[?]`
  chip is deliberate (see below), and the glyph must not depend on the dial at all: what the pane is
  doing and who drives it are different questions.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

