---
id: decision-351
title: a frozen Fresh is as stale as a frozen needs you
date: '2027-01-02T11:00:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-02. The human, on the same session they had just asked about: *"i feel fresh is currently
show the working session too, so i think you may want to check"*. They were right, and it was not a
feature request — `docs/SPEC.md` already promised the opposite.

THE GATE ASKED THE WRONG QUESTION. `refresh` overrode a row's recorded posture with `Working` when
the pane was visibly busy, but only `if v.posture.needs_attention()`. That covered the case it was
written for (a question settled in the terminal keeping `needs you` on a working row) and missed the
quiet one. On a row pmd does not drive, NOTHING advances the ledger — so `Fresh` is exactly as frozen
as `NeedsYou`, and a Standard session mid-turn drew the quiet word.

SPEC, under "At Work, Waiting and Monitoring", already said: *"On a session that the supervisor does
not drive, live activity wins over recorded state … A working terminal therefore sets the state that
the dashboard shows."* So the code disagreed with the spec. No new guarantee was needed, only the
arm.

**Measured on a real dashboard, against a control.** One Standard row, one tmux session printing a
timestamp every 100ms on the socket the dashboard probes:

| build | row | glyph |
|---|---|---|
| gate without the `Fresh` arm | `idle [?] · claude` | `○` |
| with it | `working [?] · claude` | `●` |

THE GLYPH WAS WRONG TOO, which is the part a word-level reading misses: `attention::status_category`
reads the posture, so a working session drew the IDLE glyph and sorted as idle. The preview head
agreed with it, and `next` read `you drive it` rather than `working`.

**Chosen:** the condition moves into `live_work_outranks_the_record`, a pure predicate beside the
loop, and gains `|| v.posture == Posture::Fresh`. Pure because the loop it came from needs a whole
`App` and a real pane to exercise, and this is the only logic in it.

Every other posture is left alone, and a test says so: `Running` and `Monitoring` exist only on a row
pmd drives, which the first clause excludes, and `Working` is already the answer.
→ "fresh draws as idle, and travels as fresh" (2027-01-02), which renamed the word this entry fixes
the meaning of.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

