---
id: decision-346
title: a row's age comes from the pane, and the ledger is the fallback
date: '2027-01-02T11:00:51Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01. Reported by the human from their own dashboard: the age column "doesn't work for some
sessions". It worked for every row that had a ledger and for none that did not.

**Measured on their fleet before changing anything.** Every week-value on screen matched the real
`updated_at` exactly — montage 288h drew `1w`, prototypes 398h drew `2w`, blackbolt 576h drew `3w`,
start-up 858h drew `5w`, SoundTroopers 2058h drew `12w`. SIX rows drew `—`, and every one of them
had a session DIRECTORY with NO `state.json`. Two of the six were enabled with live tmux sessions
whose `#{session_activity}` was minutes old.

**So the rule was exactly "has pmd ever driven this row".** `read_agent_loop` takes `last_activity`
from the ledger's `updated_at`, and only pmd writes that. pmtui creates the session directory for
the human-owned files; the ledger appears the first time pmd drives the row. A Standard row pmd
never drives therefore has no age for ever, while its terminal is in front of the person.

**Chosen: the NEWER of the terminal's own activity and the ledger.** tmux keeps
`#{session_activity}` per session and has all along; `list_sessions` was asking only for
`#{session_name}`. One `list-sessions` per refresh answers for every row at once, which is why this
is not a per-row probe twice a second.

THE NEWER OF THE TWO, not the pane alone. The ledger is the only answer left for a row whose server
is gone, and a person reading the column means "when did anything last happen", which neither source
always holds.

**The comment above that cell already described this design and the code never implemented it.** It
said the source was "the driver's `observed_at`, else the ledger's `updated_at`". `observed_at` is
written in two places, both inside `job_engine`, and it never reached a view. A comment that
describes a fallback which does not exist is worse than none: it is why the column went unexamined.

**Rejected: remove the column and its tracking.** The human asked for that first and then withdrew
it, correctly. The number was right wherever it had data, and `last_activity` is also `row_order`'s
newest-first tiebreak, so removing the field would have changed row ordering as a side effect of a
display fix.

**An empty map is NO ANSWER, not no activity.** An unreachable server returns nothing, and a row
whose server is gone keeps the age its ledger holds. A line whose stamp does not parse is skipped
for the same reason.

**CI FAILED THE PER-FILE GATE ON THE DEFAULT TRAIT BODY, which is the second time today an additive
default went uncovered.** `tmux/driver.rs` dropped to 93.1% functions because BOTH drivers override
`session_activity`, so the default never ran in the unit suite. An additive default is a behaviour —
"a driver that claims nothing reports no activity" — and it needs the test that says so, which the
lib's own fake provides by not overriding it. Worth knowing before the next `fn … { Default }` on
this trait.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

