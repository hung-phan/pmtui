---
id: decision-353
title: a host exports one answer about a session, not two
date: '2027-01-02T11:01:01Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-02. The human, from their laptop: *"i still see the pmtui-claude on session 1. the glyph is
working, but below it still says idle [S]"*, and then, which is what located it: *"when i run pmtui
remotely it shows correct. when i view from mac, it display idle"*.

I FIRST BLAMED A STALE BINARY, and said so as the risk on that answer. Both machines were on v0.5.12.
The human checked and refuted it.

THE LISTING CARRIES TWO FIELDS AND THEY DISAGREED. Measured on this repository's own session while it
was mid-turn:

    {"state": "fresh", "working": true, "needs_you": false, "tier": "standard"}

A receiving dashboard draws its GLYPH from `working` and its WORD from `state`, so one row reported
a turn and no turn at once — a filled glyph beside `idle`. Both dashboards were correct; the host
was not.

MINE DIRECTLY, AND RECENT. "the word follows the pane the glyph follows" (2027-01-02) widened the
DASHBOARD's correction from `needs_attention` to include `Fresh`. The listing has the same
correction, and to clear a regression `pmtui-codex` found I reverted `message_cli.rs` WHOLESALE —
which was right for the regression and took the widening with it. A revert is not a no-op on the part
of the change that was correct.

**Chosen:** the listing's gate now fires on `Fresh` as well, and KEEPS its own strict pane test.

`Some(true)` HERE AND `!= Some(false)` ON THE DASHBOARD, which is the distinction that cost three
regressions to learn. This command has no cross-tick state: `None` means one short recheck found NO
movement. The dashboard runs a multi-frame gate, where `None` means not yet CONFIRMED idle. A test
pins each side, and mutating either kills exactly its own test.

→ "the word follows the pane the glyph follows" (2027-01-02), whose widening this completes, and
"fresh draws as idle, and travels as fresh" (2027-01-02) for why the exported word is still `fresh`.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

