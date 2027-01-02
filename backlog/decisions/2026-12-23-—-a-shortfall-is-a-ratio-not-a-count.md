---
id: decision-237
title: 2026-12-23 — a shortfall is a ratio, not a count
date: '2027-01-02T10:58:29Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
`state::turn_signal_health` called a row `Partial` when `report_generation - turns >
TURN_SIGNAL_LAG_MAX` (5). That slack is ABSOLUTE, so it is a lifetime allowance, not a rate: a
session that misses five turn ends in its first week is still `Partial` a year later, however many
turns it has signalled since.

**Evidence.** The repository's own fixture is 661 turns against 668 reports — seven missing, 98.95%
present — and the absolute rule called it `Partial`. `src/job_engine/drive.rs:591-594, 628-632`
then tells the human "pmd misses most turn ends … restart the session", which is false by two
orders of magnitude and asks for a restart that fixes nothing.

**Chosen.** `Partial` now needs BOTH conditions: more than `TURN_SIGNAL_LAG_MAX` missing AND the
shortfall at or above `TURN_SIGNAL_SHORTFALL_NUM / TURN_SIGNAL_SHORTFALL_DEN` (1/5) of the reports.
A short session keeps the absolute floor, so a 1-of-20 row is still `Partial`; a long one is judged
on its rate. `a_long_session_missing_one_percent_of_its_turns_is_healthy` pins 661/668 `Healthy`,
1/20 `Partial`, and the 80/81-of-100 boundary. Both mutations are killed: dropping the ratio fails
the new test, dropping the absolute floor fails three older ones.

**Rejected.** Widening `TURN_SIGNAL_LAG_MAX` — it moves the lifetime cliff without removing it. A
windowed count over the last N reports is the better instrument and was not taken: it needs
per-report history that `AgentLoopState` does not keep, so it is a storage change, not a predicate
change.

**WHAT THE RATIO DOES NOT FIX, measured by `pmtui-codex` against the compiled classifier.** The
ratio is a LIFETIME ADVISORY THRESHOLD, explicitly chosen at 20% and UNCALIBRATED as a detector of a
present failure. Three holes survive it, and the first cut of this entry claimed otherwise:

- **The wording was still false where the ratio first fires.** 80 bytes against 100 reports
  classifies `Partial`, and `drive.rs` then said "pmd misses most turn ends". 20 missing of 100 is
  not "most". So the ratio alone did not make that sentence true — the SENTENCE had to change, and
  it did: the stop now reports the two counts and says the agent may be mid-task, instead of naming
  a cause and ordering a restart.
- **A present outage takes hundreds of reports to surface.** From 1000/1000 with no further bytes,
  1000/1249 is still `Healthy`; 1000/1250 is the first `Partial`. And if the outstanding wake
  produced no report either, NEITHER counter advances, so even that crossing never arrives.
- **A recovered deficit persists.** The reverse of the same arithmetic: a session that failed and
  then recovered keeps its shortfall.

**So the diagnosis now checks the one fact it can prove.** `turn_count_at_nudge` is the byte count at
the nudge this debt belongs to (`nudge.rs:194-201`), and it needs no new history. `Partial` is
attributed to the hook ONLY when `turns <= turn_count_at_nudge` — a true "none since the nudge".
An ADVANCE means the hook fired for the very turn the ceiling is about, and an ABSENT baseline
cannot support a no-advance claim at all; both fall through to the generic "has not reported" stop,
which is true whatever the cause. No advance still proves nothing on its own — it cannot separate a
still-running turn from a failed hook — which is why the wording reports counts rather than a
verdict. 661/668 does not prove the agent went quiet either.

**THIS BRANCH IS REACHABLE, AND THE FIRST CUT SHIPPED A FALSE CLAUSE WITHOUT IT.** I argued the gate
was dead — if the count advanced the turn ended, so the hold would be over — and `pmtui-codex` traced
the path that refutes it: `report_debt_backstop` runs at `drive.rs:406` and RETURNS before the byte
is consulted at `:423`, so the ceiling fires with `turn_finished_since_nudge()` TRUE whenever
`idle_confirmation_ready` never gets two matching captures. The repository's own intermittent-hook
test was exactly that state — the signal grew from 0 to 1 AFTER the nudge — so the stop told the
human "pmd saw no turn end" about a turn pmd had seen end. The test is now split: one case seeds the
byte BEFORE the nudge as a true unchanged control, one grows it after as the counterexample, and one
clears the baseline. All three mutations are killed in both directions.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

