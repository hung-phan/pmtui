---
id: decision-306
title: 2026-12-31 — a scheduled occurrence is keyed by its instant, not by its day
date: '2027-01-02T10:59:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Chosen:** a scheduled task carries a five-field `cron` expression, and pmd's latch records the
INSTANT of the occurrence it last spent (`SchedulerState.fired_at`) rather than the local day
(`fired_day`). `occurrence_id` hashes that instant. `--at HH:MM` survives as sugar that writes
`M H * * *`, so one field reaches disk and `schedule::when_to_cron` is the only door into it.

**Evidence:** the day index was not a representation cron could be added on top of. `fired_day`
can say "today is done"; it cannot say "09:00 is done and 09:20 is not". Worse, `occurrence_id`
hashed `(entry_id, day)`, and the broker's claim is keyed by that id — so on `*/10 * * * *` all six
of an hour's requests hash alike, the claim folds them into one child, and the entry fires ONCE A
DAY in silence. Wrong 143 times in 144, with no error anywhere. The mutation
`occurrence / 86_400` restores exactly that and is killed by
`a_sub_daily_rule_publishes_one_child_per_occurrence`.

A COMPARISON WITH `kirodotdev/KiroCrew` SETTLED TWO OF THE FOUR SUB-DECISIONS. Their main engine
keeps `last_run_ts` and no per-occurrence key, and stamps it at run END — their own comment concedes
the run "spans up to the job's own longest jitter wait plus its time limit". `fire.rs` spends the
occurrence BEFORE publishing, and that order is kept: a child that runs long must not make its own
next occurrence due. They also set no `day_or` anywhere, so their DOM/DOW behaviour is croniter's
default rather than a decision; `cron::date_matches` decides it explicitly, OR'ing only when BOTH
fields are restricted and treating a full `1-31` as restricted where `*` is not.

**The grace window needed a second bound, and the obvious one does not close it.** `GRACE_S` is one
hour, which is longer than the interval of every sub-hourly expression: a laptop waking at 09:59 with
`0 * * * *` finds the 09:00 occurrence 59 minutes old, inside the window, and fires it one minute
before 10:00 fires — two children a minute apart. Bounding the window by the interval
(`min(GRACE_S, next - occurrence)`) was tried first and FAILS this very case, because that interval
IS 3600s. The rule that closes it compares the two distances: catch up only while the missed
occurrence is nearer than the next one. Killed by
`catching_up_stops_at_the_midpoint_to_the_next_occurrence`.

**Rejected: `at_sod` and `cron` coexisting as two fields.** Two evaluators, two render branches and a
"which one wins" question for every later reader. A legacy `at_sod` IS a cron expression — `M H * * *`
names the identical rule — so the migration is lossless and happens at the serde edge, with no file
rewrite and no change to `--at`. An entry carrying NEITHER field gets the empty string, which fails
`cron_refusal` and refuses only itself, rather than defaulting to a midnight nobody chose.

**Rejected: a cron crate.** Every dependency in `Cargo.toml` is justified as already transitively
present, and the candidates pull `chrono` into a crate that deliberately has no date dependency and
hand-rolls `local_day_index`. The parser is 260 lines of pure arithmetic with `civil_from_days`
written out longhand, which is what `src/schedule.rs` exists to hold.

**Rejected: KiroCrew's `kind: "every" | "at" | "cron"` tagged union and its jitter.** The union is
three catch-up rules where one is needed; `*/n` covers the intervals a daily-task tool wants and a
one-shot is a task a person runs by hand. Jitter spreads load across many bots on one gateway, which
is why their UI shows "Waiting" where a next-run time belongs — pmtui fires at most 16 children
globally into a tmux server of its own, so there is no herd to spread, and the price would be
`src/schedule.rs`'s whole premise that pmd and the dashboard answer "when does this run?" identically.

**Consequence:** a late appointment now keeps its WHOLE window across midnight. The old code clamped
the grace to the end of the day and documented it as a feature; it was the day index being unable to
say "yesterday's occurrence is still owed". And `fire::keep_schedules` reports a missed occurrence
only when a latch already existed, because an entry with none has no history — without that, a fresh
pmd announced a missed window for every task it had just picked up.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

