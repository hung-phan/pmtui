---
id: TASK-52
title: 2026-12-07 — a working session on another machine finally goes green
status: Done
assignee: []
created_date: '2027-01-02T11:01:50Z'
labels:
  - journal
dependencies: []
ordinal: 52000
workflow_history:
  - at: '2027-01-02T11:01:51Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `message --list` falls back to `DEFAULT_SOCKET` when `$TMUX` is unset, and
classifies each live session's own pane to fill `working`.

**Why** — reported as "when it was executing sth, i don't see green status". Measured on the live
devbox session mid-turn: the wire said `live=false`, `working=null` while the pane showed
`Bloviating... (28s)`. Two independent causes and both had to go — that session has no
`.project-state` directory at all, so the turn-end signal file the hook would write does not exist;
and the listing had no driver over ssh at all, because it read `$TMUX`, which ssh never sets.
`display::status_category` was right to refuse the loud glyph on "not known"; nothing could tell it
otherwise.

**What holds** — only `Busy` is evidence of work. One capture cannot confirm idle, so an
idle-looking pane stays `null` rather than `false`; a pane that is gone is `false`. It costs no
extra ssh, because the classification rides the one listing call the poll already makes. And
`--list` did NOT grow a `--socket` flag: the dashboard polls every host with that exact argv, so an
un-upgraded host would have failed the whole poll with exit 2 and lost all its rows.

**Evidence** — proven over real ssh against real tmux: a busy pane reads `live=true working=true`
where the installed build could only say `working=null`, and an idle one reads `null`. Five unit
tests, each checked by reverting the guard it names.

**Review found eleven things, and two were defects in this change.** I had computed `live` from
`is_alive` ALONE, so a `remain-on-exit` corpse — which still lists, and still shows its last frame
— read as Busy and would have reported a dead agent as working indefinitely. That is the precise
false green `display::status_category` carries a warning about, and I had reintroduced it for
remote rows while claiming to "match the local definition": the local path maps Busy to working
too, but only behind an `is_alive && !pane_dead` guard I had dropped. And the fix was INCOMPLETE —
a far Standard row mid-turn but holding a stale `needs-you.json` still crossed as `needs you`,
because `status_category` tests `needs_attention()` before the Standard arm, so the reported bug
survived in that shape. Both fixed, both pinned, and my first test for the second one PASSED with
the correction reverted because its fixture had no `config.json` and so never reached `needs you`
at all.

Review also corrected two claims I had written down: rows do NOT vanish for an un-upgraded host
(they freeze and go `stale`, and the far side's usage error is printed), and the skew-free way to
pass the socket is an `env PMTUI_SOCKET=` prefix rather than a flag — so the alternative I
"rejected" was the wrong one. Five source comments and an AGENTS.md bullet still asserted the old
"always false over ssh" behaviour; all corrected, including one where my own edit had swallowed the
previous bullet's closing rule.
<!-- SECTION:FINAL_SUMMARY:END -->
